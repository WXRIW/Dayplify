using System.Text.Json;
using Microsoft.Data.Sqlite;

namespace Dayplify;

// Optional, read-only compatibility with Microsoft To Do for Windows 2.182.
// Its cache is private to the app and the layout can change between releases.
internal static class TodoAttachmentCache
{
    internal readonly record struct Key(string ListId, string TaskId, string ETag);

    internal static string Root => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "Packages", "Microsoft.Todos_8wekyb3d8bbwe", "LocalState", "AccountsRoot");

    internal static Dictionary<Key, string[]> Find(string root, Key[] requested)
    {
        var found = new Dictionary<Key, string[]>();
        if (requested.Length == 0 || !Directory.Exists(root) || !Plain(root)) return found;
        var seen = new HashSet<Key>();
        foreach (string account in Directory.EnumerateDirectories(root))
        {
            string database = Path.Combine(account, "todosqlite.db");
            string files = Path.Combine(account, "Attachments");
            if (!Plain(account) || !File.Exists(database) || !Plain(database)
                || !Directory.Exists(files) || !Plain(files)) continue;
            using var db = new SqliteConnection(new SqliteConnectionStringBuilder
            {
                DataSource = database, Mode = SqliteOpenMode.ReadOnly, Pooling = false, DefaultTimeout = 1
            }.ToString());
            db.Open();
            using var query = db.CreateCommand();
            query.CommandText = """
                SELECT l.local_id, l.display_name, l.client_state, l.entity_subtype, l.delete_after_sync
                FROM task_folders f JOIN tasks t ON t.task_folder_local_id = f.local_id
                JOIN linked_entities l ON l.task_local_id = t.local_id
                WHERE f.online_id = $list AND t.online_id = $task AND $tag = 'W/"' || t.change_key || '"'
                  AND f.deleted = 0 AND f.delete_after_sync = 0 AND t.deleted = 0 AND t.delete_after_sync = 0
                  AND l.deleted = 0 AND l.entity_type = 'file'
                ORDER BY l.position, l.local_id
                """;
            var list = query.Parameters.Add("$list", SqliteType.Text);
            var task = query.Parameters.Add("$task", SqliteType.Text);
            var tag = query.Parameters.Add("$tag", SqliteType.Text);
            foreach (var key in requested)
            {
                list.Value = key.ListId;
                task.Value = key.TaskId;
                tag.Value = key.ETag;
                using var reader = query.ExecuteReader();
                if (!reader.Read()) continue;
                if (!seen.Add(key))
                {
                    found.Remove(key);
                    continue;
                }
                var paths = new List<string>();
                do
                {
                    // One unavailable file leaves the entire task pending.
                    if (CachedPath(files, reader) is not { } path || paths.Contains(path, StringComparer.OrdinalIgnoreCase))
                    {
                        paths.Clear();
                        break;
                    }
                    paths.Add(path);
                } while (reader.Read());
                if (paths.Count > 0) found.Add(key, paths.ToArray());
            }
        }
        return found;
    }

    private static bool Plain(string path) => !File.GetAttributes(path).HasFlag(FileAttributes.ReparsePoint);

    private static string? CachedPath(string files, SqliteDataReader row)
    {
        if (row.IsDBNull(0) || row.IsDBNull(1) || row.IsDBNull(2)
            || row.GetString(3) != "exchange-file-attachment" || row.GetInt32(4) != 0) return null;
        string id = row.GetString(0), name = row.GetString(1);
        if (!id.StartsWith("LOCAL_ID_", StringComparison.Ordinal) || !Guid.TryParseExact(id.AsSpan(9), "N", out _)
            || name.Length == 0 || name is "." or ".." || name.IndexOfAny(Path.GetInvalidFileNameChars()) >= 0)
            return null;
        // Build paths only from validated components. Never open a path supplied by client_state.
        string folder = Path.Combine(files, id);
        string path = Path.Combine(folder, name);
        using var state = JsonDocument.Parse(row.GetString(2));
        var info = state.RootElement;
        return info.TryGetProperty("State", out var status) && status.GetInt32() == 3
            && info.TryGetProperty("FilePath", out var stored)
            && string.Equals(stored.GetString(), path, StringComparison.OrdinalIgnoreCase)
            && Directory.Exists(folder) && Plain(folder) && File.Exists(path) && Plain(path)
            ? path : null;
    }
}
