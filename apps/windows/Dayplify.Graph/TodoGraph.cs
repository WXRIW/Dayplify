using System.Buffers;
using System.Net;
using System.Net.Http.Headers;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Dayplify.Graph;

public sealed class TodoGraphException(string key, HttpStatusCode? status = null) : Exception(key)
{
    public HttpStatusCode? Status { get; } = status;
}

// A single read-only import. The caller disables HTTP redirects and supplies a
// token for the same signed-in account throughout list selection and download.
public sealed class TodoGraph(HttpClient http, Func<CancellationToken, Task<string>> getToken,
    Func<CancellationToken, Task<string>>? refreshToken = null, int maxConcurrency = 4)
{
    private const string ListsUrl = "https://graph.microsoft.com/v1.0/me/todo/lists";
    private const string NextLink = "@odata.nextLink";

    private readonly int concurrency = Math.Clamp(maxConcurrency, 1, 4);
    private readonly SemaphoreSlim requests = new(Math.Clamp(maxConcurrency, 1, 4));
    private readonly SemaphoreSlim tokenGate = new(1);
    private readonly object gate = new();
    private long pausedUntil;
    private int retriesTotal;
    private sealed record RequestInfo(string Resource, HttpStatusCode? Status);
    private volatile RequestInfo last = new("none", null);
    public string LastResource => last.Resource;
    public HttpStatusCode? LastStatus => last.Status;
    public int RetryCount => retriesTotal;
    public int AuthRetryCount { get; private set; }
    public int RequestCount => requestCount;
    private int requestCount;
    private long nextAttachmentRefresh;

    // Cap cumulative response bodies, including chunked transfers, before
    // buffering the snapshot. The core also checks the final serialized size.
    private sealed class Budget
    {
        private long remaining = 64 * 1024 * 1024;

        internal async Task<JsonObject> ReadAsync(HttpContent content, CancellationToken ct, bool binary)
        {
            if (content.Headers.ContentLength > Interlocked.Read(ref remaining))
                throw new TodoGraphException("GraphTooLarge");
            using var body = await content.ReadAsStreamAsync(ct).ConfigureAwait(false);
            using var bytes = new MemoryStream();
            var buffer = ArrayPool<byte>.Shared.Rent(32768);
            try
            {
                int size;
                while ((size = await body.ReadAsync(buffer.AsMemory(), ct).ConfigureAwait(false)) != 0)
                {
                    if (Interlocked.Add(ref remaining, -size) < 0)
                        throw new TodoGraphException("GraphTooLarge");
                    if (binary && bytes.Length + size > 25 * 1024 * 1024)
                        throw new TodoGraphException("GraphTooLarge");
                    bytes.Write(buffer, 0, size);
                }
            }
            finally { ArrayPool<byte>.Shared.Return(buffer, clearArray: true); }
            if (binary)
                return new JsonObject
                {
                    ["size"] = bytes.Length,
                    ["contentBytes"] = Convert.ToBase64String(bytes.GetBuffer(), 0, (int)bytes.Length)
                };
            return JsonNode.Parse(bytes.GetBuffer().AsSpan(0, (int)bytes.Length),
                documentOptions: new() { AllowDuplicateProperties = false }) as JsonObject ?? throw Invalid();
        }
    }

    private static TodoGraphException Invalid() => new("GraphInvalid");

    private static string Required(JsonNode? value) =>
        value is JsonValue v && v.TryGetValue<string>(out var s) && !string.IsNullOrWhiteSpace(s)
            ? s : throw Invalid();

    private static string Segment(JsonObject row)
    {
        string id = Required(row["id"]);
        return id is "." or ".." ? throw Invalid() : Uri.EscapeDataString(id);
    }

    public async Task<JsonArray> ListsAsync(CancellationToken ct)
    {
        var lists = await CollectionAsync(ListsUrl, new Budget(), ct).ConfigureAwait(false);
        foreach (var list in lists.Cast<JsonObject>())
        {
            Required(list["displayName"]);
            if (list["isShared"]?.GetValueKind() is not (null or JsonValueKind.True or JsonValueKind.False))
                throw Invalid();
        }
        return lists;
    }

    public async Task<JsonObject> SnapshotAsync(IEnumerable<JsonObject> lists,
        IProgress<(int Lists, int Tasks)> progress, CancellationToken ct, bool includeAttachments = true,
        Action<int, HttpStatusCode, JsonObject>? attachmentDenied = null)
    {
        var snapshot = new JsonArray();
        var budget = new Budget();
        int count = 0;
        foreach (var list in lists)
        {
            ct.ThrowIfCancellationRequested();
            string path = $"{ListsUrl}/{Segment(list)}/tasks";
            var tasks = await CollectionAsync(path, budget, ct, expandChildren: true).ConfigureAwait(false);
            // Materialize each node before dispatch. Workers mutate disjoint
            // subtrees, leaving the original task and file order intact.
            int listIndex = snapshot.Count;
            var options = new ParallelOptions { MaxDegreeOfParallelism = concurrency, CancellationToken = ct };
            await Parallel.ForEachAsync(tasks.Cast<JsonObject>().ToArray(), options, async (task, cancel) =>
            {
                cancel.ThrowIfCancellationRequested();
                string url = $"{path}/{Segment(task)}";
                await ChildrenAsync(task, url, "checklistItems", budget, cancel).ConfigureAwait(false);
                await ChildrenAsync(task, url, "linkedResources", budget, cancel).ConfigureAwait(false);
                bool omitFiles = !includeAttachments;
                if (includeAttachments)
                {
                    try { await AttachmentsAsync(task, url, budget, cancel).ConfigureAwait(false); }
                    catch (TodoGraphException ex) when (ex.Message == "GraphRejected" && attachmentDenied != null
                        && ex.Status is HttpStatusCode.Unauthorized or HttpStatusCode.Forbidden)
                    {
                        // Only a caller that can warn before confirmation may accept
                        // an incomplete file collection. Never save a partial one.
                        lock (gate) attachmentDenied(listIndex, ex.Status.Value, task);
                        omitFiles = true;
                    }
                }
                if (omitFiles)
                {
                    // Preserve hasAttachments so the preview still warns about files.
                    task.Remove("attachments");
                    task.Remove("attachments" + NextLink);
                }
                lock (gate)
                {
                    if (++count % 10 == 0)
                        progress.Report((listIndex, count));
                }
            }).ConfigureAwait(false);
            var copy = list.DeepClone().AsObject();
            copy["tasks"] = tasks;
            snapshot.Add(copy);
            progress.Report((snapshot.Count, count));
        }
        ct.ThrowIfCancellationRequested();
        return new JsonObject { ["value"] = snapshot };
    }

    // Only fetch missing files. Stage each task separately so a rejected or
    // incomplete response cannot replace the preview or its confirmation proof.
    public async Task<JsonArray?[]> RetryAttachmentsAsync(
        (JsonObject List, JsonObject Task)[] pending, CancellationToken ct)
    {
        var results = new JsonArray?[pending.Length];
        var budget = new Budget();
        var options = new ParallelOptions { MaxDegreeOfParallelism = concurrency, CancellationToken = ct };
        await Parallel.ForEachAsync(Enumerable.Range(0, pending.Length), options, async (index, cancel) =>
        {
            var (list, task) = pending[index];
            if (task["attachments"] != null || task["hasAttachments"]?.GetValueKind() == JsonValueKind.False)
                return;
            var url = $"{ListsUrl}/{Segment(list)}/tasks/{Segment(task)}";
            var copy = new JsonObject { ["hasAttachments"] = task["hasAttachments"]?.DeepClone() };
            try
            {
                await AttachmentsAsync(copy, url, budget, cancel, rawFirst: true).ConfigureAwait(false);
                var files = copy["attachments"]!.AsArray();
                // Match the core's file-name limits before merging this task into
                // the preview. One invalid task must not roll back the whole batch.
                foreach (var file in files)
                {
                    string name = Required(file!["name"]);
                    if (name.AsSpan().ContainsAny("/\\:\0") || System.Text.Encoding.UTF8.GetByteCount(name) > 1024)
                        throw Invalid();
                }
                copy.Remove("attachments");
                results[index] = files;
            }
            catch (TodoGraphException ex) when (ex.Message is "GraphRejected" or "GraphInvalid"
                || ex.Status is HttpStatusCode.NotFound or HttpStatusCode.Gone)
            {
                // A task or file can disappear between preview and retry. Keep
                // the other complete results and leave this task pending.
            }
        }).ConfigureAwait(false);
        return results;
    }

    private async Task AttachmentsAsync(JsonObject task, string url, Budget budget, CancellationToken ct,
        bool rawFirst = false)
    {
        var flag = task["hasAttachments"]?.GetValueKind();
        if (flag is not (null or JsonValueKind.True or JsonValueKind.False))
            throw Invalid();
        if (flag == JsonValueKind.False && task["attachments"] == null && task["attachments" + NextLink] == null)
            return;
        var files = await ChildrenAsync(task, url, "attachments", budget, ct).ConfigureAwait(false);
        if (files.Count == 0 && flag == JsonValueKind.True)
            throw Invalid();
        if (files.Count == 0) return;
        var options = new ParallelOptions { MaxDegreeOfParallelism = concurrency, CancellationToken = ct };
        await Parallel.ForEachAsync(files.Cast<JsonObject>().ToArray(), options, async (file, cancel) =>
        {
            // The attachments collection normally omits contentBytes.
            var path = $"{url}/attachments/{Segment(file)}";
            JsonObject? raw = null;
            bool missingName = rawFirst && file["name"] == null;
            bool tryRawFirst = rawFirst && !missingName && file["contentBytes"] == null;
            if (tryRawFirst)
            {
                // Some personal accounts return HTTP 200 with an empty body.
                // Verify the bytes against the listing, then fall back to JSON.
                try
                {
                    raw = await ReadAsync(path + "/$value", budget, cancel, binary: true).ConfigureAwait(false);
                    long length = raw["size"]!.GetValue<long>();
                    if (length > 0 && FileSize(file) == length)
                    {
                        file["contentBytes"] = raw["contentBytes"]!.DeepClone();
                        return;
                    }
                }
                catch (TodoGraphException ex) when (ex.Message is "GraphRejected" or "GraphUnavailable") { }
            }
            long? detailSize = null;
            if (file["contentBytes"] == null || missingName)
            {
                var detail = await ReadAsync(path, budget, cancel).ConfigureAwait(false);
                if (Required(detail["id"]) != Required(file["id"]))
                    throw Invalid();
                detailSize = FileSize(detail);
                foreach (var (key, value) in detail)
                    if (file[key] == null) file[key] = value?.DeepClone();
            }
            // IsValid ignores whitespace. The core requires standard padded Base64
            // without whitespace, so reject it here before combining retry results.
            if (file["contentBytes"] is not JsonValue valueNode || !valueNode.TryGetValue<string>(out var encoded)
                || !System.Buffers.Text.Base64.IsValid(encoded, out int actual)
                || encoded.Length != System.Buffers.Text.Base64.GetMaxEncodedToUtf8Length(actual))
                throw Invalid();
            long? reported = FileSize(file);
            // The listing and the detail can disagree. Either mismatch needs
            // independent confirmation even if the other size looks right.
            if (reported == actual && detailSize != null)
                reported = detailSize;
            if (actual == 0 && reported != 0)
                throw Invalid();
            if (reported != null && reported != actual)
            {
                // Graph sometimes reports a larger size than the actual file.
                // Keep the original value and normalize only when both content
                // endpoints agree. The offline importer still enforces exact size.
                // A collection may already contain contentBytes. In that case
                // even the retry path has not requested the raw bytes yet.
                if (!tryRawFirst)
                    raw = await ReadAsync(path + "/$value", budget, cancel, binary: true).ConfigureAwait(false);
                if (raw?["contentBytes"]?.GetValue<string>() != encoded)
                    throw Invalid();
                file["graphReportedSize"] = reported.Value;
                file["size"] = actual;
            }
        }).ConfigureAwait(false);
    }

    private static long? FileSize(JsonObject file)
    {
        if (file["size"] == null) return null;
        return file["size"] is JsonValue size && size.TryGetValue<long>(out long n) && n >= 0
            ? n : throw Invalid();
    }

    private async Task<JsonArray> ChildrenAsync(JsonObject task, string url, string key,
        Budget budget, CancellationToken ct)
    {
        var initial = task[key] as JsonArray;
        if (initial == null && (task[key] != null || task[key + NextLink] != null))
            throw Invalid();
        var rows = await CollectionAsync($"{url}/{key}", budget, ct, initial: initial,
            continuation: task[key + NextLink]).ConfigureAwait(false);
        task.Remove(key + NextLink);
        if (initial == null)
            task[key] = rows;
        return rows;
    }

    private async Task<JsonArray> CollectionAsync(string path, Budget budget, CancellationToken ct,
        bool expandChildren = false, JsonArray? initial = null, JsonNode? continuation = null)
    {
        var rows = initial ?? new JsonArray();
        var seen = new HashSet<string>(StringComparer.Ordinal);
        var expectedSegments = new Uri(path).Segments.Select(Uri.UnescapeDataString).ToArray();
        string? next = initial == null ? path : continuation == null ? null : Required(continuation);
        while (next != null)
        {
            // Keep Graph's paging token intact. Reject cross-origin and
            // cross-collection links before asking for a bearer token.
            if (!Uri.TryCreate(next, UriKind.Absolute, out var uri)
                || uri.Scheme != "https" || uri.Host != "graph.microsoft.com" || !uri.IsDefaultPort
                || uri.UserInfo != "" || uri.Fragment != ""
                || !uri.Segments.Select(Uri.UnescapeDataString).SequenceEqual(expectedSegments)
                || !seen.Add(uri.AbsoluteUri))
                throw Invalid();
            var page = await ReadAsync(next, budget, ct, expandChildren).ConfigureAwait(false);
            expandChildren = false;
            if (page["value"] is not JsonArray items)
                throw Invalid();
            foreach (var item in items)
                rows.Add(item?.DeepClone());
            next = page[NextLink] == null ? null : Required(page[NextLink]);
        }
        var ids = new HashSet<string>(StringComparer.Ordinal);
        foreach (var row in rows)
            if (!ids.Add(Required((row as JsonObject)?["id"]))) throw Invalid();
        return rows;
    }

    private async Task<JsonObject> ReadAsync(string url, Budget budget, CancellationToken ct,
        bool expandChildren = false, bool binary = false)
    {
        // The same ceiling applies to tasks and nested downloads of file contents.
        await requests.WaitAsync(ct).ConfigureAwait(false);
        try { return await SendAsync(url, budget, ct, expandChildren, binary).ConfigureAwait(false); }
        finally { requests.Release(); }
    }

    private async Task<JsonObject> SendAsync(string url, Budget budget, CancellationToken ct, bool expandChildren, bool binary)
    {
        try
        {
            int retries = 0;
            bool refreshed = false;
            int? rejectedGeneration = null;
            while (true)
            {
                ct.ThrowIfCancellationRequested();
                // Respect Retry-After across all workers sharing this account.
                long delay;
                while ((delay = Volatile.Read(ref pausedUntil) - Environment.TickCount64) > 0)
                    await Task.Delay(TimeSpan.FromMilliseconds(delay), ct).ConfigureAwait(false);
                var endpoint = expandChildren ? url + "?$expand=checklistItems,linkedResources&$top=100" : url;
                using var request = new HttpRequestMessage(HttpMethod.Get, endpoint);
                string resource = request.RequestUri!.Segments[^1].TrimEnd('/') switch
                {
                    "lists" => "lists",
                    "tasks" => "tasks",
                    "checklistItems" => "steps",
                    "linkedResources" => "links",
                    "attachments" => "attachments",
                    _ => "attachment_content"
                };
                string token;
                int generation;
                await tokenGate.WaitAsync(ct).ConfigureAwait(false);
                try
                {
                    // Concurrent 401s from the same token share one refresh.
                    if (rejectedGeneration == AuthRetryCount)
                    {
                        token = await refreshToken!(ct).ConfigureAwait(false);
                        AuthRetryCount++;
                    }
                    else token = await getToken(ct).ConfigureAwait(false);
                    generation = AuthRetryCount;
                    rejectedGeneration = null;
                }
                finally { tokenGate.Release(); }
                last = new(resource, null);
                request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", token);
                using var timeout = CancellationTokenSource.CreateLinkedTokenSource(ct);
                timeout.CancelAfter(TimeSpan.FromMinutes(2));
                Interlocked.Increment(ref requestCount);
                using var response = await http.SendAsync(request, HttpCompletionOption.ResponseHeadersRead,
                    timeout.Token).ConfigureAwait(false);
                var status = response.StatusCode;
                last = new(resource, status);
                if (expandChildren && status is HttpStatusCode.BadRequest or HttpStatusCode.NotImplemented)
                {
                    // Some accounts reject $expand. Read the plain collection
                    // and fetch missing child collections separately.
                    expandChildren = false;
                    continue;
                }
                if (status == HttpStatusCode.Unauthorized && refreshToken != null)
                {
                    bool attachment = resource is "attachments" or "attachment_content";
                    if (!refreshed && (!attachment || generation != AuthRetryCount ||
                        Environment.TickCount64 >= Volatile.Read(ref nextAttachmentRefresh)))
                    {
                        // Retry only this GET, keeping the exact URL and paging token.
                        refreshed = true;
                        rejectedGeneration = generation;
                        Interlocked.Increment(ref retriesTotal);
                        continue;
                    }
                    // Repeated attachment-specific denials must not trigger a
                    // request to the identity provider for every task in a list.
                    if (attachment && refreshed) Volatile.Write(ref nextAttachmentRefresh, Environment.TickCount64 + 60_000);
                }
                if (status is HttpStatusCode.Unauthorized or HttpStatusCode.Forbidden)
                    throw new TodoGraphException("GraphRejected", status);
                if (status is HttpStatusCode.TooManyRequests or HttpStatusCode.ServiceUnavailable
                    or HttpStatusCode.BadGateway or HttpStatusCode.GatewayTimeout)
                {
                    var retry = response.Headers.RetryAfter;
                    var wait = retry?.Delta ?? retry?.Date - DateTimeOffset.UtcNow ?? TimeSpan.FromSeconds(1 << retries);
                    if (++retries > 3 || wait > TimeSpan.FromMinutes(2))
                        throw new TodoGraphException("GraphBusy");
                    Interlocked.Increment(ref retriesTotal);
                    lock (gate)
                        pausedUntil = Math.Max(pausedUntil, Environment.TickCount64 + (long)Math.Ceiling(wait.TotalMilliseconds));
                    continue;
                }
                if (status != HttpStatusCode.OK)
                    throw new TodoGraphException("GraphUnavailable", status);
                return await budget.ReadAsync(response.Content, timeout.Token, binary).ConfigureAwait(false);
            }
        }
        catch (JsonException) { throw Invalid(); }
        catch (Exception ex) when (ex is HttpRequestException or IOException or OperationCanceledException)
        {
            ct.ThrowIfCancellationRequested();
            throw new TodoGraphException("GraphUnavailable");
        }
    }
}
