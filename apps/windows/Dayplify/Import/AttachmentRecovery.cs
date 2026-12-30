using System.Security.Cryptography;
using System.Text.Json.Nodes;
using Dayplify.Graph;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Dayplify;

public sealed partial class MainWindow
{
    private sealed record MissingAttachment(int Index, string ListName, JsonObject Task)
    {
        public bool HasFiles => Task["hasAttachments"]?.GetValue<bool>() == true;
        public bool Missing => Task["attachments"] == null;
        public string Label => Ui.F("LabelWithDetail", Task["title"], ListName);
    }

    private enum AttachmentSource { LocalFiles, Cache, Microsoft }

    private void ReviewWithAttachments(ContentDialog dialog, string source, JsonObject snapshot, JsonNode preview,
        List<MissingAttachment> denied, ImportLog log, Func<CancellationToken, Task<TodoGraph>>? authorizeAttachments)
    {
        if (denied.Count == 0)
        {
            PrepareReview(dialog, source, preview, log, snapshot);
            return;
        }

        var pending = denied.Where(item => item.Missing).ToArray();
        CheckBox? accept = null;
        var options = new StackPanel { Spacing = 8 };
        foreach (var item in denied.Where(item => !item.Missing))
        {
            string names = string.Join(", ", item.Task["attachments"]!.AsArray().Select(f => f!["name"]!.ToString()));
            options.Children.Add(GraphText($"{item.Label}\n{names}"));
        }
        if (pending.Length > 0)
        {
            accept = new CheckBox
            {
                Name = "AcceptMissingFiles", Content = GraphText(Ui.Get("GraphAcceptMissingFiles")),
                HorizontalAlignment = HorizontalAlignment.Stretch
            };
            accept.Checked += (_, _) => dialog.IsPrimaryButtonEnabled = true;
            accept.Unchecked += (_, _) => dialog.IsPrimaryButtonEnabled = false;
            options.Children.Add(GraphText(Ui.F("GraphMissingFiles", pending.Length, pending.Count(item => item.HasFiles))));
            var picker = new ComboBox
            {
                Name = "MissingTask", Header = Ui.Get("GraphChooseTask"), HorizontalAlignment = HorizontalAlignment.Stretch,
                ItemsSource = pending.Select(item => item.Label).ToArray(), SelectedIndex = 0
            };
            var choose = new Button { Content = Ui.Get("GraphAddLocalFiles"), Name = "AddLocalFiles" };
            var recover = new Button { Content = Ui.Get("GraphUseCache"), Name = "UseTodoCache" };
            var online = new Button { Content = Ui.Get("GraphRetryAttachments"), Name = "RetryOnlineFiles" };
            var error = GraphText("");
            error.Name = "RecoveryStatus";
            if (authorizeAttachments != null)
            {
                options.Children.Add(GraphText(Ui.Get("GraphAttachmentPermission")));
                options.Children.Add(online);
            }
            options.Children.Add(error);
            options.Children.Add(recover);
            options.Children.Add(picker);
            options.Children.Add(choose);
            online.Click += async (_, _) => await Repair(AttachmentSource.Microsoft);
            recover.Click += async (_, _) => await Repair(AttachmentSource.Cache);
            choose.Click += async (_, _) => await Repair(AttachmentSource.LocalFiles);
            async Task Repair(AttachmentSource method)
            {
                if (picker.SelectedIndex < 0) return;
                var item = pending[picker.SelectedIndex];
                bool previouslyEnabled = dialog.IsPrimaryButtonEnabled;
                dialog.IsSecondaryButtonEnabled = false;
                online.IsEnabled = false;
                dialog.IsPrimaryButtonEnabled = recover.IsEnabled = choose.IsEnabled = picker.IsEnabled = false;
                accept.IsEnabled = false;
                error.Text = "";
                try
                {
                    if (method == AttachmentSource.Microsoft)
                    {
                        using var cancel = new CancellationTokenSource(TimeSpan.FromMinutes(5));
                        void Cancel(ContentDialog sender, ContentDialogClosingEventArgs args) => cancel.Cancel();
                        dialog.Closing += Cancel;
                        try
                        {
                            error.Text = Ui.Get("GraphBrowser");
                            log.Write("attachment_retry=authorizing");
                            var reader = await authorizeAttachments!(cancel.Token);
                            cancel.Token.ThrowIfCancellationRequested();
                            error.Text = Ui.Get("GraphReadingAttachments");
                            var requests = pending.Select(target =>
                                (snapshot["value"]![target.Index]!.AsObject(), target.Task)).ToArray();
                            var files = await log.ReadGraph(reader, () => reader.RetryAttachmentsAsync(requests, cancel.Token));
                            cancel.Token.ThrowIfCancellationRequested();
                            var additions = new List<(JsonObject Task, JsonArray Files)>();
                            for (int index = 0; index < files.Length; index++)
                                if (files[index] is { } group) additions.Add((pending[index].Task, group));
                            if (additions.Count == 0)
                            {
                                log.Write("attachment_retry=unavailable");
                                error.Text = Ui.Get("GraphAttachmentRetryFailed");
                                return;
                            }
                            await ApplyAttachments(snapshot, preview, additions);
                            log.Write($"attachment_retry=complete tasks={additions.Count} files={additions.Sum(a => a.Files.Count)}");
                        }
                        finally { dialog.Closing -= Cancel; }
                    }
                    else if (method == AttachmentSource.Cache)
                    {
                        error.Text = Ui.Get("ImportPreparing");
                        var requests = new Dictionary<TodoAttachmentCache.Key, JsonObject>();
                        foreach (var target in pending)
                        {
                            if (!target.HasFiles || target.Task["@odata.etag"] is not JsonValue tag
                                || !tag.TryGetValue<string>(out var version)) continue;
                            requests.Add(new(snapshot["value"]![target.Index]!["id"]!.GetValue<string>(),
                                target.Task["id"]!.GetValue<string>(), version), target.Task);
                        }
                        var root = App.IsAutomated ? Path.Combine(App.DataRoot, "TestToDo") : TodoAttachmentCache.Root;
                        var matches = await Task.Run(() => TodoAttachmentCache.Find(root, requests.Keys.ToArray()));
                        if (!dialog.IsLoaded) return;
                        log.Write($"cache_matches={matches.Count} pending={pending.Length}");
                        if (matches.Count == 0)
                        {
                            error.Text = Ui.Get("GraphCacheUnavailable");
                            return;
                        }
                        await AddFileGroups(snapshot, preview, matches.Select(m => (requests[m.Key], m.Value)));
                        log.Write($"cache_files={matches.Values.Sum(paths => paths.Length)}");
                    }
                    else
                    {
                        var paths = await PickAttachments(recovery: true);
                        if (paths.Length == 0 || !dialog.IsLoaded) return;
                        await AddLocalFiles(snapshot, item.Task, preview, paths);
                        log.Write($"local_files={paths.Length} list={item.Index + 1}");
                    }
                    if (dialog.IsLoaded)
                        ReviewWithAttachments(dialog, source, snapshot, preview, denied, log, authorizeAttachments);
                }
                catch (Exception ex)
                {
                    log.Write($"attachment_source={method} error={ex.GetType().Name}");
                    error.Text = method switch
                    {
                        AttachmentSource.Microsoft when ex is TodoGraphException => Ui.Get(ex.Message),
                        AttachmentSource.Microsoft => Ui.Get("GraphAttachmentRetryFailed"),
                        AttachmentSource.Cache => Ui.Get("GraphCacheUnavailable"),
                        _ => ex.Message
                    };
                }
                finally
                {
                    if (dialog.IsLoaded && pending.All(target => target.Missing))
                    {
                        recover.IsEnabled = choose.IsEnabled = picker.IsEnabled = true;
                        accept.IsEnabled = true;
                        dialog.IsSecondaryButtonEnabled = true;
                        online.IsEnabled = true;
                        dialog.IsPrimaryButtonEnabled = previouslyEnabled;
                    }
                }
            }
        }
        PrepareReview(dialog, source, preview, log, snapshot, options, accept);
    }

    private Task AddLocalFiles(JsonObject snapshot, JsonObject task, JsonNode preview, string[] paths) =>
        AddFileGroups(snapshot, preview, new[] { (task, paths) });

    private async Task AddFileGroups(JsonObject snapshot, JsonNode preview,
        IEnumerable<(JsonObject Task, string[] Paths)> groups)
    {
        var additions = new List<(JsonObject Task, JsonArray Files)>();
        long total = 0;
        foreach (var (task, paths) in groups)
        {
            var files = new JsonArray();
            foreach (var path in paths)
            {
                await using var stream = File.OpenRead(path);
                long length = stream.Length;
                if (length > 25 * 1024 * 1024 || (total += length) > 48 * 1024 * 1024)
                    throw new InvalidDataException(Ui.Get("GraphLocalLimit"));
                var bytes = new byte[(int)length];
                await stream.ReadExactlyAsync(bytes);
                files.Add(new JsonObject
                {
                    ["id"] = $"local-{files.Count}-{Convert.ToHexString(SHA256.HashData(bytes))}",
                    ["name"] = Path.GetFileName(path), ["size"] = length,
                    ["contentBytes"] = Convert.ToBase64String(bytes)
                });
            }
            additions.Add((task, files));
        }
        await ApplyAttachments(snapshot, preview, additions);
    }

    private async Task ApplyAttachments(JsonObject snapshot, JsonNode preview,
        List<(JsonObject Task, JsonArray Files)> additions)
    {
        // Recompute the preview and proof over the exact bytes that will be committed.
        foreach (var (task, files) in additions) task["attachments"] = files;
        try
        {
            var updated = await core.Run(new { op = "preview_graph", snapshot });
            preview["proof"] = updated["proof"]!.DeepClone();
            preview["summary"] = updated["summary"]!.DeepClone();
        }
        catch
        {
            foreach (var (task, _) in additions) task.Remove("attachments");
            throw;
        }
    }
}
