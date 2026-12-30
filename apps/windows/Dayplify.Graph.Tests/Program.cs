using System.Net;
using System.Net.Http.Headers;
using System.Text.Json.Nodes;
using Dayplify.Graph;

const string root = "https://graph.microsoft.com/v1.0/me/todo/lists";
const string tasks = root + "/L%2B%3D/tasks";
const string expanded = tasks + "?$expand=checklistItems,linkedResources&$top=100";
const string steps = tasks + "/a/checklistItems";
const string files = tasks + "/a/attachments";
var progress = new ProgressLog();
var handler = new MockGraph();
using var http = new HttpClient(handler);
int tokenCount = 0;
var graph = new TodoGraph(http, cancel =>
{
    cancel.ThrowIfCancellationRequested();
    return Task.FromResult($"test-{++tokenCount}");
}, maxConcurrency: 1);

static void Check(bool condition, string description)
{
    if (!condition)
        throw new Exception(description);
}

static async Task Fail(string key, Func<Task> operation)
{
    try { await operation(); }
    catch (TodoGraphException ex) when (ex.Message == key) { return; }
    throw new Exception($"Expected {key}.");
}

handler.Reply(root, $$"""
    {"value":[{"id":"L+=","displayName":"中文","isShared":true}],
     "@odata.nextLink":"{{root}}?$skiptoken=a%2B%3D"}
    """);
handler.Reply(root + "?$skiptoken=a%2B%3D", """{"value":[{"id":"B","displayName":"Other"}]}""");
var all = await graph.ListsAsync(default);
Check(all.Count == 2, "list paging");
var selected = all.Take(1).Cast<JsonObject>().ToArray();
Task<JsonObject> Read() => graph.SnapshotAsync(selected, progress, default);
handler.Status(expanded, 429);
handler.Reply(expanded, $$"""
    {"value":[{
        "id":"a","title":"Walk","status":"completed","importance":"high",
        "isReminderOn":true,"reminderDateTime":{"dateTime":"2026-12-01T06:30:00.0000000","timeZone":"China Standard Time"},
        "dueDateTime":{"dateTime":"2026-12-01T00:00:00","timeZone":"China Standard Time"},
        "linkedResources":[],"checklistItems":[{"id":"s","displayName":"Boots","isChecked":true}],
        "checklistItems@odata.nextLink":"{{steps}}?$skip=1",
        "hasAttachments":true
    }],"@odata.nextLink":"{{tasks}}?$skip=1"}
    """);
handler.Reply(tasks + "?$skip=1", """
    {"value":[{"id":"b","title":"Other","status":"notStarted","hasAttachments":false,"linkedResources":[],"checklistItems":[],
               "isReminderOn":true,"reminderDateTime":{"dateTime":"2026-11-01T01:30:00","timeZone":"America/New_York"}}]}
    """);
handler.Reply(steps + "?$skip=1", """{"value":[{"id":"t","displayName":"Hat","isChecked":false}]}""");
handler.Reply(files, $$"""
    {"value":[{"id":"f=","name":"Invoice.txt","size":7}],"@odata.nextLink":"{{files}}?$skip=1"}
    """);
handler.Reply(files + "?$skip=1", """{"value":[]}""");
handler.Reply(files + "/f%3D", """{"id":"f=","name":"Invoice.txt","size":7,"contentType":"text/plain","contentBytes":"SW52b2ljZQ=="}""");
var result = await Read();
var list = result["value"]![0]!;
var a = list["tasks"]![0]!;
var b = list["tasks"]![1]!;
Check(result["value"]!.AsArray().Count == 1 && list["displayName"]!.ToString() == "中文"
    && list["isShared"]!.GetValue<bool>() && selected[0]["tasks"] == null, "list selection");
Check(progress.Last == (1, 2) && handler.Count == tokenCount, "progress and per-request tokens");
Check(!result.ToString().Contains("@odata.nextLink"), "all continuations resolved");
Check(a["checklistItems"]!.AsArray().Count == 2 && a["checklistItems"]![0]!["isChecked"]!.GetValue<bool>(),
    "expanded steps and child paging");
Check(a["attachments"]![0]!["contentType"]!.ToString() == "text/plain", "attachment detail metadata");
Check(a["attachments"]![0]!["contentBytes"]!.ToString() == "SW52b2ljZQ==", "attachment content");
Check(a["reminderDateTime"]!["dateTime"]!.ToString() == "2026-12-01T06:30:00.0000000"
    && a["dueDateTime"]!["dateTime"]!.ToString() == "2026-12-01T00:00:00", "original reminder and due date");
Check(b["reminderDateTime"]!["timeZone"]!.ToString() == "America/New_York", "ambiguous reminder left for preview");

handler.Status(expanded, 400);
handler.Reply(tasks, """{"value":[{"id":"a","title":"Walk","status":"completed","hasAttachments":false}]}""");
handler.Reply(steps, """{"value":[{"id":"s","displayName":"Boots","isChecked":true}]}""");
handler.Reply(tasks + "/a/linkedResources", """{"value":[{"id":"link","displayName":"Details"}]}""");
var fallback = (await Read())["value"]![0]!["tasks"]![0]!;
Check(fallback["checklistItems"]!.AsArray().Count == 1 &&
    fallback["linkedResources"]![0]!["displayName"]!.ToString() == "Details", "expand fallback");

handler.Reply(expanded, """
    {"value":[{"id":"a","title":"Walk","status":"notStarted","linkedResources":[],"checklistItems":[],"isReminderOn":true,
               "reminderDateTime":{"dateTime":"2026-07-01T12:30:00","timeZone":"America/New_York"}},
              {"id":"b","title":"Run","status":"notStarted","linkedResources":[],"checklistItems":[],"hasAttachments":false,
               "isReminderOn":true,"reminderDateTime":{"dateTime":"2026-07-01T12:30:00+08:00","timeZone":"UTC"}}]}
    """);
handler.Reply(files, """{"value":[]}""");
var dated = (await Read())["value"]![0]!["tasks"]!;
Check(dated[0]!["attachments"]!.AsArray().Count == 0, "missing attachment flag checked explicitly");
Check(dated[0]!["reminderDateTime"]!["dateTime"]!.ToString() == "2026-07-01T12:30:00"
    && dated[1]!["reminderDateTime"]!["dateTime"]!.ToString() == "2026-07-01T12:30:00+08:00",
    "preserve local timestamp and explicit offset");

foreach (string bad in new[] { "https://graph.microsoft.com.example.com/v1.0/me/todo/lists",
             "http://graph.microsoft.com/v1.0/me/todo/lists", "https://graph.microsoft.com:444/v1.0/me/todo/lists",
             "https://test@graph.microsoft.com/v1.0/me/todo/lists", root + "/wrong", root, root + "#fragment", "relative" })
{
    handler.Reply(root, $$"""{"value":[],"@odata.nextLink":"{{bad}}"}""");
    await Fail("GraphInvalid", () => graph.ListsAsync(default));
}
handler.Reply(expanded, """{"value":[{"id":"a","linkedResources":[],"checklistItems":[],"checklistItems@odata.nextLink":"https://example.org/"}]}""");
await Fail("GraphInvalid", Read);
handler.Reply(expanded, $$"""{"value":[],"@odata.nextLink":"{{root}}/L%2B%3D%2Ftasks?$skip=1"}""");
await Fail("GraphInvalid", Read);
handler.Reply(root, $$"""{"value":[{"id":"a","displayName":"First"}],"@odata.nextLink":"{{root}}?$skip=1"}""");
handler.Reply(root + "?$skip=1", """{"value":[{"id":"a","displayName":"Duplicate"}]}""");
await Fail("GraphInvalid", () => graph.ListsAsync(default));
handler.Reply(expanded, $$"""{"value":[{"id":"a"}],"@odata.nextLink":"{{tasks}}?$skip=1"}""");
handler.Status(tasks + "?$skip=1", 401);
await Fail("GraphRejected", Read);
Check(graph.LastResource == "tasks" && graph.LastStatus == HttpStatusCode.Unauthorized &&
    graph.RetryCount == 1, "task request diagnostics exclude paging links and IDs");
handler.Reply(expanded, """{"value":[{"id":"a","linkedResources":[],"checklistItems":[],"hasAttachments":true}]}""");
handler.Reply(files, """{"value":[{"id":"f","name":"Missing.txt"}]}""");
handler.Reply(files + "/f", """{"id":"f"}""");
await Fail("GraphInvalid", Read);
Check(graph.LastResource == "attachment_content" && graph.LastStatus == HttpStatusCode.OK,
    "attachment validation diagnostics exclude the file ID");
handler.Reply(expanded, """{"value":[{"id":"a","linkedResources":[],"checklistItems":[],"hasAttachments":true,"attachments":[{"id":"f"}]}]}""");
var withoutFiles = await graph.SnapshotAsync(selected, progress, default, includeAttachments: false);
var skipped = withoutFiles["value"]![0]!["tasks"]![0]!;
Check(skipped["hasAttachments"]!.GetValue<bool>() && skipped["attachments"] == null,
    "skip file requests and preserve warning for preview");
handler.Reply(root, """{"value":[{}]}""");
await Fail("GraphInvalid", () => graph.ListsAsync(default));
handler.Reply(root, """{"value":[{"id":"A","displayName":"Other","isShared":"no"}]}""");
await Fail("GraphInvalid", () => graph.ListsAsync(default));
handler.Reply(root, """{"value":[],"value":[]}""");
await Fail("GraphInvalid", () => graph.ListsAsync(default));
handler.Status(root, 403);
await Fail("GraphRejected", () => graph.ListsAsync(default));
handler.Status(root, 302);
await Fail("GraphUnavailable", () => graph.ListsAsync(default));
for (int i = 0; i < 4; ++i)
    handler.Status(root, 503);
await Fail("GraphBusy", () => graph.ListsAsync(default));
handler.Oversized(root);
await Fail("GraphTooLarge", () => graph.ListsAsync(default));
using var cts = new CancellationTokenSource();
handler.Status(root, 429, delay: 60);
// The retry pause applies to the entire reader. Isolate it from later scenarios.
var throttled = new TodoGraph(http, _ => Task.FromResult($"test-{++tokenCount}"));
var waiting = throttled.ListsAsync(cts.Token);
cts.Cancel();
try { await waiting; throw new Exception("Expected cancellation"); }
catch (OperationCanceledException) when (cts.IsCancellationRequested) { }

// Simulate a late failure. The first six lists must never be requested again.
int refreshes = 0;
var renewable = new TodoGraph(http, _ => Task.FromResult($"test-{++tokenCount}"), cancel =>
{
    cancel.ThrowIfCancellationRequested();
    refreshes++;
    return Task.FromResult($"test-{++tokenCount}");
}, maxConcurrency: 1);
var largeSelection = new List<JsonObject>();
foreach (var count in new[] { 353, 91, 160, 799, 4, 535 })
{
    string id = $"list-{largeSelection.Count}";
    largeSelection.Add(new JsonObject { ["id"] = id });
    var rows = Enumerable.Range(0, count).Select(i => new { id = $"t{i}", checklistItems = Array.Empty<object>(), linkedResources = Array.Empty<object>(), hasAttachments = false });
    handler.Reply($"{root}/{id}/tasks?$expand=checklistItems,linkedResources&$top=100", System.Text.Json.JsonSerializer.Serialize(new { value = rows }));
}
largeSelection.Add(selected[0]);
handler.Reply(expanded, """{"value":[{"id":"a","linkedResources":[],"checklistItems":[],"hasAttachments":true}]}""");
handler.Status(files, 401);
handler.Reply(files, """{"value":[{"id":"file","contentBytes":"YQ=="}]}""");
var recovered = await renewable.SnapshotAsync(largeSelection, progress, default);
Check(refreshes == 1 && renewable.AuthRetryCount == 1 && progress.Last == (7, 1943)
    && recovered["value"]![6]!["tasks"]![0]!["attachments"]!.AsArray().Count == 1,
    "401 retried only at failed attachment after 1942 tasks");

handler.Reply(expanded, """
    {"value":[{"id":"a","linkedResources":[],"checklistItems":[],"hasAttachments":true,"attachments":[{"id":"partial","contentBytes":"YQ=="},{"id":"f"}]},
        {"id":"b","linkedResources":[],"checklistItems":[]},{"id":"c","linkedResources":[],"checklistItems":[]},{"id":"d","linkedResources":[],"checklistItems":[]}]}
    """);
handler.Status(files + "/f", 401);
handler.Status(files + "/f", 401);
handler.Status(tasks + "/b/attachments", 401);
handler.Status(tasks + "/c/attachments", 403);
handler.Reply(tasks + "/d/attachments", """{"value":[{"id":"file","contentBytes":"Yg=="}]}""");
var denied = new List<(int, int)>();
var incomplete = await renewable.SnapshotAsync(selected, progress, default,
    attachmentDenied: (index, status, _) => denied.Add((index, (int)status)));
var remaining = incomplete["value"]![0]!["tasks"]!.AsArray();
Check(denied.SequenceEqual([(0, 401), (0, 401), (0, 403)]) && refreshes == 2 &&
    remaining.Count == 4 && remaining[0]!["attachments"] == null && remaining[0]!["hasAttachments"]!.GetValue<bool>()
    && remaining[3]!["attachments"]!.AsArray().Count == 1, "report denied files, discard partial data and keep other tasks and files");

handler.Status(expanded, 401);
handler.Status(expanded, 401);
await Fail("GraphRejected", () => renewable.SnapshotAsync(selected, progress, default,
    attachmentDenied: (_, _, _) => throw new Exception("task failures must not be skipped")));
Check(refreshes == 3, "task access failure still stops after one refresh");
handler.Status(root, 403);
await Fail("GraphRejected", () => renewable.ListsAsync(default));
Check(refreshes == 3, "no token refresh on forbidden");
Check(handler.Done && handler.Count == tokenCount, "all expected requests consumed");
var missing = new JsonObject { ["id"] = "a", ["hasAttachments"] = true };
var other = new JsonObject { ["id"] = "b", ["hasAttachments"] = true };
handler.Reply(files, """{"value":[{"id":"1","name":"x","size":3},{"id":"2","name":"y","size":2}]}""");
handler.Bytes(files + "/1/$value", [1,2,3]);
handler.Bytes(files + "/2/$value", []);
handler.Reply(files + "/2", """{"id":"2","size":2,"contentBytes":"BAU="}""");
handler.Status(tasks + "/b/attachments", 403);
var retry = await graph.RetryAttachmentsAsync([(selected[0],missing),(selected[0],other),
    (selected[0],a.AsObject()), (selected[0],b.AsObject())], default);
Check(retry[0] is { Count: 2 } restored && restored.Parent == null
    && restored[0]!["contentBytes"]!.ToString() == "AQID" && restored[1]!["contentBytes"]!.ToString() == "BAU="
    && retry.Skip(1).All(x => x == null) && missing["attachments"] == null && other["attachments"] == null,
    "retry only missing files, fall back to JSON for an empty HTTP 200, preserve preview and partial denials");
handler.Reply(files, """{"value":[{"id":"1","name":"x","contentBytes":"AQID"},{"id":"2","name":"y","size":2}]}""");
handler.Bytes(files + "/2/$value", []);
handler.Reply(files + "/2", """{"id":"2","size":2,"contentBytes":""}""");
Check((await graph.RetryAttachmentsAsync([(selected[0],missing)],default))[0] == null && handler.Done,
    "an empty download must leave the whole task pending");
const string largerSize = """{"value":[{"id":"1","name":"x.png","size":306}]}""";
const string detail = """{"id":"1","name":"x.png","size":306,"contentBytes":"AQID"}""";
handler.Reply(files, largerSize);
handler.Bytes(files + "/1/$value", [1, 2, 3]);
handler.Reply(files + "/1", detail);
var verified = (await graph.RetryAttachmentsAsync([(selected[0], missing)], default))[0]![0]!;
Check(verified["size"]!.ToString() == "3" && verified["graphReportedSize"]!.ToString() == "306"
    && verified["contentBytes"]!.ToString() == "AQID", "both endpoints confirm the actual length");
handler.Reply(files, $$"""{"value":[{{detail}}]}""");
handler.Bytes(files + "/1/$value", [1, 2, 3]);
handler.Status(tasks + "/b/attachments", 404);
var mixed = await graph.RetryAttachmentsAsync([(selected[0], missing), (selected[0], other)], default);
Check(JsonNode.DeepEquals(mixed[0]![0], verified) && mixed[1] == null && handler.Done,
    "retry verifies inline bytes and preserves other results if a task disappeared");
handler.Reply(files, largerSize);
handler.Bytes(files + "/1/$value", [1, 2, 4]);
handler.Reply(files + "/1", detail);
Check((await graph.RetryAttachmentsAsync([(selected[0], missing)], default))[0] == null,
    "two different responses of the same length must not be accepted");
handler.Reply(expanded, """{"value":[{"id":"a","linkedResources":[],"checklistItems":[],"hasAttachments":true}]}""");
handler.Reply(files, largerSize);
handler.Reply(files + "/1", detail);
handler.Bytes(files + "/1/$value", [1, 2, 3]);
var original = (await Read())["value"]![0]!["tasks"]![0]!["attachments"]![0]!;
Check(JsonNode.DeepEquals(original, verified) && handler.Done, "read-only and optional retry normalize the same file");
// A listing can be stale by the time the attachment detail arrives.
const string smallerListing = """{"value":[{"id":"1","name":"x.png","size":3}]}""";
foreach (bool agree in new[] { false, true })
{
    handler.Reply(expanded, """{"value":[{"id":"a","linkedResources":[],"checklistItems":[],"hasAttachments":true}]}""");
    handler.Reply(files, smallerListing);
    handler.Reply(files + "/1", detail);
    handler.Bytes(files + "/1/$value", agree ? [1, 2, 3] : [1, 2, 4]);
    if (!agree)
        await Fail("GraphInvalid", Read);
    else
        Check(JsonNode.DeepEquals((await Read())["value"]![0]!["tasks"]![0]!["attachments"]![0], verified),
            "a matching listing size cannot hide a mismatch in the attachment detail");
    Check(handler.Done, "mismatched detail size must be verified against the raw bytes");
}
handler.Reply(files, """{"value":[{"id":"1","name":"empty","contentBytes":""}]}""");
Check((await graph.RetryAttachmentsAsync([(selected[0], missing)], default))[0] == null,
    "empty bytes without a reported size leave the task pending");
handler.Reply(files, """{"value":[{"id":"1","name":"empty","size":0,"contentBytes":""}]}""");
Check((await graph.RetryAttachmentsAsync([(selected[0], missing)], default))[0] is { Count: 1 } && handler.Done,
    "a confirmed zero-byte file is valid");
handler.Reply(files, """{"value":[{"id":"1","size":3}]}""");
handler.Reply(files + "/1", """{"id":"1","name":"from-detail.txt","contentBytes":"AQID"}""");
handler.Reply(tasks + "/b/attachments", """{"value":[{"id":"2","size":3,"contentBytes":"AQID"}]}""");
handler.Reply(tasks + "/b/attachments/2", """{"id":"2","size":3,"contentBytes":"AQID"}""");
var named = await graph.RetryAttachmentsAsync([(selected[0], missing), (selected[0], other)], default);
Check(named[0]?[0]?["name"]?.ToString() == "from-detail.txt" && named[1] == null && handler.Done,
    "recover missing names from details and leave only nameless tasks pending");
// One invalid attachment must not roll back another task's successful retry.
foreach (var (name, encoded) in new[]
{
    ("bad.txt", "AQ ID"), ("bad.txt", "AQ\r\nID"), ("bad.txt", "AQID    "),
    ("folder/file.txt", "AQID"), ("folder\\file.txt", "AQID"), ("a:b", "AQID"), ("a\0b", "AQID"),
    (new string('文', 342), "AQID")
})
{
    handler.Reply(files, System.Text.Json.JsonSerializer.Serialize(new
    {
        value = new[] { new { id = "1", name, size = 3, contentBytes = encoded } }
    }));
    handler.Reply(tasks + "/b/attachments", """{"value":[{"id":"2","name":"ok.txt","size":2,"contentBytes":"AQI="}]}""");
    var pair = await graph.RetryAttachmentsAsync([(selected[0], missing), (selected[0], other)], default);
    Check(pair[0] == null && pair[1]?[0]?["contentBytes"]?.ToString() == "AQI=" && handler.Done,
        $"invalid attachment blocked another task's recovery: {name} / {encoded}");
}
var limitName = new string('文', 341) + "x";
handler.Reply(files, $$"""{"value":[{"id":"1","name":"{{limitName}}","size":1,"contentBytes":"AQ=="}]}""");
Check((await graph.RetryAttachmentsAsync([(selected[0], missing)], default))[0]?[0]?["name"]?.ToString() == limitName,
    "accept the full 1024 UTF-8 bytes allowed by the core");
JsonObject? baseline = null;
foreach (int concurrency in new[] { 1, 4 })
{
    var parallelHandler = new ParallelGraph();
    using var client = new HttpClient(parallelHandler);
    string token = "old";
    var download = new TodoGraph(client, _ => Task.FromResult(token), async cancel =>
    {
        await Task.Delay(20, cancel);
        return token = "new";
    }, concurrency);
    var clock = System.Diagnostics.Stopwatch.StartNew();
    var counts = new ProgressLog();
    var snapshot = await download.SnapshotAsync(selected, counts, default);
    Console.WriteLine($"Parallelism {concurrency}: {clock.ElapsedMilliseconds} ms, peak {parallelHandler.Peak}, {download.RequestCount} requests");
    Check(parallelHandler.Peak == concurrency && download.AuthRetryCount == 1, "bounded concurrency and shared refresh");
    Check(counts.Last == (1, 24) && snapshot["value"]![0]!["tasks"]![0]!["attachments"]!.AsArray().Count == 6,
        "complete attachments and progress");
    baseline ??= snapshot;
    Check(JsonNode.DeepEquals(baseline, snapshot), "parallel snapshot preserves task and attachment order");
}
using (var cancel = new CancellationTokenSource())
{
    var blocked = new ParallelGraph(block: true);
    using var client = new HttpClient(blocked);
    var download = new TodoGraph(client, _ => Task.FromResult("new"));
    var work = download.SnapshotAsync(selected, new ProgressLog(), cancel.Token);
    await blocked.Full.Task.WaitAsync(TimeSpan.FromSeconds(5));
    cancel.Cancel();
    try { await work.WaitAsync(TimeSpan.FromSeconds(5)); throw new Exception("Expected concurrent cancellation"); }
    catch (OperationCanceledException) when (cancel.IsCancellationRequested) { }
    Check(blocked.Active == 0 && download.RequestCount == 5, "cancellation drains active requests and stops pending work");
}
Console.WriteLine("PASS Microsoft To Do graph paging, selection, steps, files, time zones, retries and error handling");

sealed class ProgressLog : IProgress<(int Lists, int Tasks)>
{
    public (int Lists, int Tasks) Last { get; private set; }
    public void Report((int Lists, int Tasks) value)
    {
        if (value.Lists == 0 && Last.Lists == 0 && value.Tasks < Last.Tasks) throw new Exception("Progress went backwards");
        Last = value;
    }
}

sealed class ParallelGraph(bool block = false) : HttpMessageHandler
{
    private readonly object gate = new();
    private int active;
    public int Active => active;
    public TaskCompletionSource Full { get; } = new(TaskCreationOptions.RunContinuationsAsynchronously);
    public int Peak { get; private set; }
    protected override async Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken ct)
    {
        var segments = request.RequestUri!.Segments;
        string id = segments[^1];
        static HttpResponseMessage Json(object value) => new(HttpStatusCode.OK)
        {
            Content = new StringContent(System.Text.Json.JsonSerializer.Serialize(value))
        };
        if (id == "tasks")
            return Json(new { value = Enumerable.Range(0, 24).Select(i => new { id = $"t{i}", checklistItems = Array.Empty<object>(), linkedResources = Array.Empty<object>() }) });
        lock (gate)
        {
            Peak = Math.Max(Peak, ++active);
            if (active == 4) Full.TrySetResult();
        }
        try
        {
            if (block) await Task.Delay(Timeout.Infinite, ct);
            await Task.Delay(12 + id.Length, ct);
            if (request.Headers.Authorization!.Parameter == "old") return new(HttpStatusCode.Unauthorized);
            if (id == "attachments")
                return Json(new { value = Enumerable.Range(0, segments[^2] == "t0/" ? 6 : 1).Select(n => new { id = $"f{n}" }) });
            return Json(new { id, contentBytes = Convert.ToBase64String(System.Text.Encoding.UTF8.GetBytes(segments[^3] + id)) });
        }
        finally { lock (gate) active--; }
    }
}

sealed class MockGraph : HttpMessageHandler
{
    private readonly Queue<(string Url, HttpResponseMessage Response)> replies = new();
    public int Count { get; private set; }
    public bool Done => replies.Count == 0;
    public void Bytes(string url, byte[] bytes) => replies.Enqueue((url, new(HttpStatusCode.OK)
    {
        Content = new ByteArrayContent(bytes)
    }));
    public void Reply(string url, string json) => replies.Enqueue((url, new(HttpStatusCode.OK)
    {
        Content = new StringContent(json, System.Text.Encoding.UTF8, "application/json")
    }));
    public void Status(string url, int code, int delay = 0)
    {
        var response = new HttpResponseMessage((HttpStatusCode)code);
        response.Headers.RetryAfter = new RetryConditionHeaderValue(TimeSpan.FromSeconds(delay));
        replies.Enqueue((url, response));
    }

    public void Oversized(string url)
    {
        var content = new StringContent("{}");
        content.Headers.ContentLength = 64 * 1024 * 1024 + 1;
        replies.Enqueue((url, new(HttpStatusCode.OK) { Content = content }));
    }

    protected override Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken ct)
    {
        ct.ThrowIfCancellationRequested();
        var (url, response) = replies.Dequeue();
        if (request.Method != HttpMethod.Get || request.RequestUri?.AbsoluteUri != url
            || request.Headers.Authorization?.ToString() != $"Bearer test-{++Count}")
            throw new Exception($"Unexpected request {request.Method} {request.RequestUri}. Expected GET {url}");
        return Task.FromResult(response);
    }
}
