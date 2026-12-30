using System.Diagnostics;
using Dayplify.Graph;

namespace Dayplify;

// Only log fixed event names and counters. Graph URLs, exception messages,
// file paths, credentials and user data must never be copied to this file.
internal sealed class ImportLog
{
    internal static string FilePath => Path.Combine(App.DataRoot, "import.log");
    private static readonly object Gate = new();
    private readonly string run = Guid.NewGuid().ToString("N")[..12];
    private readonly Stopwatch elapsed = Stopwatch.StartNew();
    internal string Stage { get; private set; } = "start";

    internal void Step(string stage, string details = "")
    {
        Stage = stage;
        Write(details);
    }

    internal async Task<T> ReadGraph<T>(TodoGraph graph, Func<Task<T>> read)
    {
        try { return await read(); }
        finally
        {
            Write($"last_resource={graph.LastResource} http={(int?)graph.LastStatus ?? 0} requests={graph.RequestCount} retries={graph.RetryCount} auth_retries={graph.AuthRetryCount}");
        }
    }

    internal void Write(string details)
    {
        try
        {
            lock (Gate)
            {
                Directory.CreateDirectory(App.DataRoot);
                var file = new FileInfo(FilePath);
                if (file.Exists && file.Length >= 512 * 1024)
                    File.Move(FilePath, FilePath + ".1", true);
                File.AppendAllText(FilePath, FormattableString.Invariant(
                    $"{DateTimeOffset.Now:O} run={run} ms={elapsed.ElapsedMilliseconds} stage={Stage} {details}\n"));
            }
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or System.Security.SecurityException)
        {
            // Diagnostics must never prevent a preview or a commit.
        }
    }

    internal void Failed(Exception error)
    {
        // The core currently returns localized errors, sometimes with user data.
        // Map known validation failures to fixed codes and omit all other text.
        string code = error.Message switch
        {
            "GraphInvalid" or "GraphTooLarge" or "GraphUnavailable" or "GraphBusy" or "GraphRejected" or "GraphTimeout" => error.Message,
            "缺少必填字段 title" or "Missing required field title" or "标题不能为空" or "Enter a title." => "invalid_title",
            "不支持的字段或内容格式：title" or "Unsupported field or value: title" => "invalid_title",
            "不支持的字段或内容格式：notes" or "Unsupported field or value: notes" => "invalid_note",
            "无效备注" or "Invalid note." => "invalid_note",
            "无效截止日期" or "Invalid due date." => "invalid_due_date",
            "无效的修改时间" or "Invalid modification time." => "invalid_timestamp",
            "修改为空或过长" or "The change is empty or too large." => "invalid_event_size",
            "数据仍含有分页链接，请合并所有页面后再导入" or "Pagination links remain. Combine all pages before importing." => "incomplete_pages",
            "任务标识重复" or "Duplicate task ID." => "duplicate_task",
            "列表标识重复" or "清单标识重复" or "Duplicate list ID." => "duplicate_list",
            "附件大小不符" or "Attachment size mismatch." => "attachment_size",
            "导入数据不能超过 64 MiB" or "The import data must be 64 MiB or smaller." => "too_large",
            _ when error is OperationCanceledException => "interrupted",
            _ when error.Message.StartsWith("缺少必填字段 ") || error.Message.StartsWith("Missing required field ") => "missing_field",
            _ when error.Message.StartsWith("不支持的字段或内容格式：") || error.Message.StartsWith("Unsupported field or value: ") => "invalid_field",
            _ => "unknown"
        };
        Write($"result=failed type={error.GetType().Name} hresult=0x{error.HResult:X8} code={code}");
    }
}
