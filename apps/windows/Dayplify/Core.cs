using System.Runtime.InteropServices;
using System.Text.Json;
using System.Text.Json.Nodes;
using Microsoft.Data.Sqlite;

namespace Dayplify;

internal sealed class Item(JsonNode node)
{
    public string Id => node["id"]!.GetValue<string>();
    public long Created => node["created"]!.GetValue<long>();
    public JsonObject Heads => node["heads"]!.AsObject();
    public JsonObject Fields => node["fields"]!.AsObject();
    public string? Text(string name) => Fields[name]?.GetValue<string>();
    public string Title => Text("title") ?? "";
    public string? ListEmoji => node["list_icon"]?["emoji"]?.GetValue<string>();
    public string ListLabel => node["list_icon"]?["label"]?.GetValue<string>() ?? Title;
    public string List => Text("list") ?? "inbox";
    public bool Flag(string name) => Fields[name]?.GetValue<bool>() ?? false;
    public bool Deleted => Flag("deleted");
    public DateTimeOffset? CompletedAt => node["completed_at"] is { } v ? DateTimeOffset.FromUnixTimeMilliseconds(v.GetValue<long>()) : null;
    public bool Done => Flag("done");
    public bool Star => Flag("star");
    public DateTimeOffset? DeletedAt => node["deleted_at"] is { } v ? DateTimeOffset.FromUnixTimeMilliseconds(v.GetValue<long>()) : null;
    public JsonArray Conflicts => node["conflicts"]!.AsArray();
    public IEnumerable<(string Key, JsonObject Value)> Children(string prefix) =>
        Fields.Where(p => p.Key.StartsWith(prefix + ":") && p.Value is JsonObject)
              .Select(p => (p.Key, p.Value!.AsObject()));
}

internal sealed class Core(string root, string? workspace = null)
{
    [DllImport("dayplify_core", CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr dayplify_call([MarshalAs(UnmanagedType.LPUTF8Str)] string json);
    [DllImport("dayplify_core", CallingConvention = CallingConvention.Cdecl)]
    private static extern void dayplify_free(IntPtr response);

    private readonly SemaphoreSlim _mutations = new(1);
    public string Root { get; } = root;

    internal sealed record Revision(string Identity, long Sequence, long Pending, long Waiting);

    // Read a single consistent marker without replaying the event log. The
    // event bodies are immutable. Sync can change the two outbox counts.
    internal Revision? ReadRevision()
    {
        try
        {
            using var db = new SqliteConnection(new SqliteConnectionStringBuilder
            {
                DataSource = Path.Combine(Root, "dayplify.db"), Mode = SqliteOpenMode.ReadOnly,
                Pooling = false, DefaultTimeout = 1
            }.ToString());
            db.Open();
            using var query = db.CreateCommand();
            query.CommandText = """
                SELECT (SELECT value FROM meta WHERE key='identity'),
                       (SELECT coalesce(max(seq), 0) FROM events),
                       (SELECT count(*) FROM events WHERE synced=0),
                       (SELECT count(*) FROM events WHERE synced=2)
                """;
            using var row = query.ExecuteReader();
            if (!row.Read() || row.IsDBNull(0)) return null;
            long waiting = row.GetInt64(3);
            return new(row.GetString(0), row.GetInt64(1), row.GetInt64(2) + waiting, waiting);
        }
        catch (SqliteException) { return null; } // Fall back to a validated core snapshot.
    }

    private JsonNode Invoke(object request)
    {
        var obj = JsonSerializer.SerializeToNode(request)!.AsObject();
        obj["root"] = Root;
        if (workspace != null) obj["workspace"] = workspace;
        obj["language"] = Ui.Language;
        var ptr = dayplify_call(obj.ToJsonString());
        if (ptr == IntPtr.Zero)
            throw new InvalidOperationException(Ui.Get("CoreUnavailable"));
        try
        {
            var message = JsonNode.Parse(Marshal.PtrToStringUTF8(ptr)!)!;
            if (message["error_code"]?.GetValue<string>() == "invalid_workspace")
                throw new InvalidDataException(Ui.Get("InvalidProfile"));
            if (message["error"] is JsonNode error)
                throw new InvalidOperationException(error.GetValue<string>());
            return message["data"]!;
        }
        finally { dayplify_free(ptr); }
    }

    public async Task<JsonNode> Run(object request)
    {
        await _mutations.WaitAsync();
        try
        {
            return await Task.Run(() => Invoke(request));
        }
        finally { _mutations.Release(); }
    }

    public Task<JsonNode> Edit(string? id, object changes, string kind = "task") =>
        Run(new
        {
            op = "edit",
            kind,
            id,
            changes
        });
    public Task<JsonNode> Field(string id, string name, object? value) =>
        Edit(id, new Dictionary<string, object?> { { name, value } });

    internal sealed record Login(string Username, string Url, string Profile, string Token)
    {
        public override string ToString() => Ui.F("LabelWithDetail", Username, Url);

        internal Uri? SecurityPage()
        {
            if (!Uri.TryCreate(Url, UriKind.Absolute, out var server) || !server.IsWellFormedOriginalString())
                return null;
            bool local = server.Host is "127.0.0.1" or "localhost" or "[::1]";
            if (server.Scheme != "https" && !(server.Scheme == "http" && local)) return null;
            if (server.GetLeftPart(UriPartial.Authority).Contains('@') ||
                server.Query.Length != 0 || server.Fragment.Length != 0) return null;
            return new Uri(server.AbsoluteUri.TrimEnd('/') + "/account/");
        }
    }

    public Task<JsonNode> Logout(Login login) =>
        Run(new { op = "logout", url = login.Url, token = login.Token });
    // Network work uses its own connection; local edits stay available offline.
    public Task<JsonNode> Sync(Login login) => Task.Run(() => Invoke(new { op = "sync", url = login.Url, token = login.Token }));
    public Task<JsonNode> Export(string hash, string path, Login? login) =>
        Task.Run(() => Invoke(new { op = "export", hash, path, url = login?.Url, token = login?.Token }));
}
