using System.Text.Json.Nodes;
using Dayplify.Graph;
using Microsoft.Identity.Client;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.Windows.Storage.Pickers;

namespace Dayplify;

public sealed partial class MainWindow
{
    private static string ImportReport(JsonNode report)
    {
        var rows = new List<string>
        {
            Ui.F("ImportTotals", report["lists"], report["tasks"], report["completed"]),
            Ui.F("ImportDetails", report["steps"], report["attachments"]),
            Ui.F("ImportSkipped", report["skipped"])
        };
        if (report["backfilled"]?.GetValue<int>() > 0)
            rows.Add(Ui.F("ImportBackfilled", report["backfilled"]));
        var warnings = report["warnings"]!.AsObject();
        if (warnings.Count > 0)
        {
            rows.Add("");
            rows.Add(Ui.Get("ReviewTheFollowingDifferences"));
            rows.AddRange(warnings.Select(item => Ui.F("ImportWarning", item.Key, item.Value)));
        }
        return string.Join("\n", rows);
    }

    private async void ImportTodo(object sender, RoutedEventArgs args) => await Safe(ImportTodoFile);

    internal Task ImportTodoFile() => RunImport("file", async log =>
    {
        log.Step("choose_file");
        var picker = new FileOpenPicker(AppWindow.Id)
        {
            SettingsIdentifier = "Dayplify.GraphImport",
            Title = Ui.Get("ImportFromToDoGraphJSON")
        };
        picker.FileTypeChoices.Add("Microsoft To Do JSON", [".json"]);
        if (await picker.PickSingleFileAsync() is not { } file)
        {
            log.Write("result=dismissed");
            return;
        }

        log.Step("preview");
        var preview = await core.Run(new { op = "preview_import", path = file.Path });
        var dialog = Dialog(Ui.Get("ReviewImport"), "", "");
        PrepareReview(dialog, Path.GetFileName(file.Path), preview, log);
        if (await dialog.ShowAsync() != ContentDialogResult.Primary)
            throw new ImportDismissedException();
        await SaveImport(preview, log,
            proof => core.Run(new { op = "confirm_import", path = file.Path, proof }));
    });

    private static bool EmptyImport(JsonNode summary) =>
        summary["lists"]!.GetValue<int>() == 0 && summary["tasks"]!.GetValue<int>() == 0 &&
        (summary["backfilled"]?.GetValue<int>() ?? 0) == 0;

    private void PrepareReview(ContentDialog dialog, string source, JsonNode preview, ImportLog log,
        JsonObject? snapshot = null, FrameworkElement? repair = null, CheckBox? accept = null)
    {
        var summary = preview["summary"]!;
        log.Step("review", $"lists={summary["lists"]} tasks={summary["tasks"]} skipped={summary["skipped"]} attachments={summary["attachments"]}");
        bool empty = EmptyImport(summary);
        var text = new TextBlock
        {
            Text = source + "\n\n" + ImportReport(summary) + (empty ? "" :
                Ui.Get("KeepExisting") + "\n" + (login == null ? Ui.Get("YourDataWillBeSavedOnThis") :
                    Ui.F("GraphDestination", login) + "\n" + Ui.Get("UploadOnSync"))),
            TextWrapping = TextWrapping.Wrap,
            IsTextSelectionEnabled = true
        };
        var scroll = new ScrollViewer { MaxHeight = 360 };
        dialog.IsPrimaryButtonEnabled = accept == null || empty;
        if (snapshot != null)
        {
            var status = GraphText("");
            status.Name = "GraphExportStatus";
            status.Visibility = Visibility.Collapsed;
            var panel = new StackPanel { Spacing = 10, Children = { status } };
            if (repair != null) panel.Children.Add(repair);
            if (!empty && accept != null) panel.Children.Add(accept);
            panel.Children.Add(text);
            panel.Children.Add(GraphText(ExportDescription(snapshot)));
            scroll.Content = panel;
            dialog.IsSecondaryButtonEnabled = true;
        }
        else scroll.Content = text;
        scroll.Loaded += (_, _) => log.Write("dialog=loaded");
        dialog.Title = Ui.Get("ReviewImport");
        dialog.Content = scroll;
        dialog.PrimaryButtonText = empty ? Ui.Get("Done") : Ui.Get("ConfirmImport");
        dialog.DefaultButton = repair == null || empty ? ContentDialogButton.Primary : ContentDialogButton.None;
        if (empty)
            dialog.CloseButtonText = "";
    }

    private async Task SaveImport(JsonNode preview, ImportLog log, Func<string, Task> confirm)
    {
        var summary = preview["summary"]!;
        if (EmptyImport(summary))
        {
            log.Write("result=nothing_new");
            return;
        }

        log.Step("confirm");
        await confirm(preview["proof"]!.ToString());
        log.Step("refresh", "committed=true");
        await Reload();
        LeaveSettings();
        await Go("all");
        log.Step("complete", "result=success");
        Message(ImportResult(summary));
    }

    private static string ImportResult(JsonNode summary)
    {
        int lists = summary["lists"]!.GetValue<int>(), tasks = summary["tasks"]!.GetValue<int>();
        int files = summary["attachments"]!.GetValue<int>();
        int backfilled = summary["backfilled"]?.GetValue<int>() ?? 0;
        var added = files > 0 ? Ui.F("ImportedWithAttachments", lists, tasks, files) : Ui.F("Imported", lists, tasks);
        if (backfilled == 0) return added;
        var saved = Ui.F("ImportBackfilled", backfilled);
        return lists == 0 && tasks == 0 ? saved : added + "\n" + saved;
    }

    private async void ImportMicrosoftTodo(object sender, RoutedEventArgs args) => await Safe(ImportTodoOnline);

    internal Task ImportTodoOnline() => RunImport("microsoft", async log =>
    {
        log.Step("choose_client");
        var clientId = await ChooseMicrosoftClient();
        if (clientId == null)
        {
            log.Write("result=dismissed");
            return;
        }

        using var http = new HttpClient(new HttpClientHandler { AllowAutoRedirect = false, UseCookies = false });
        log.Step("sign_in");
        var (account, graph, authorizeAttachments, available) = await GraphProgress(log, Ui.Get("GraphBrowser"), async (status, ct) =>
        {
            var (name, source, authorize) = await MicrosoftTodo.SignInAsync(clientId, http, ct);
            log.Step("lists");
            status.Text = Ui.Get("GraphLoadingLists");
            return (name, source, authorize, await log.ReadGraph(source, () => source.ListsAsync(ct)));
        });
        await ImportSelectedLists(account, graph, available, log, authorizeAttachments);
    });

    private sealed class ImportDismissedException : OperationCanceledException;

    private async Task RunImport(string source, Func<ImportLog, Task> operation)
    {
        var log = new ImportLog();
        log.Write($"source={source} workspace={(login == null ? "local" : "account")}");
        try
        {
            await SaveChanges();
            await operation(log);
        }
        catch (ImportDismissedException)
        {
            log.Write("result=dismissed");
            ImportNotice(Ui.Get("ImportStopped"), false);
        }
        catch (Exception ex)
        {
            log.Failed(ex);
            string reason = ex switch
            {
                TodoGraphException => Ui.Get(ex.Message),
                MsalException msal => Ui.F("GraphSignInError", msal.ErrorCode),
                OperationCanceledException => Ui.Get("ImportInterrupted"),
                _ => ex.Message
            };
            ImportNotice(Ui.F(log.Stage == "refresh" ? "ImportRefreshFailed" : "ImportFailed", reason), true);
        }
    }

    private void ImportNotice(string message, bool error)
    {
        if (CurrentSettings is { } page) page.ShowImportNotice(message, error);
        else Message(message, error);
    }

    private static TextBlock GraphText(string text) => new()
    {
        Text = text, TextWrapping = TextWrapping.Wrap, IsTextSelectionEnabled = true
    };

    private async Task<string?> ChooseMicrosoftClient()
    {
        var configured = MicrosoftTodo.ConfiguredId();
        var clientId = new TextBox
        {
            Name = "GraphClientId", Header = Ui.Get("GraphClientId"), Text = configured,
            MaxLength = 40, IsSpellCheckEnabled = false, IsTextPredictionEnabled = false
        };
        var registration = new HyperlinkButton
        {
            Content = Ui.Get("GraphRegister"), Padding = new Thickness(0, 4, 0, 4),
            NavigateUri = new Uri("https://portal.azure.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade")
        };
        var setup = new StackPanel
        {
            Spacing = 8, Children = { GraphText(Ui.Get("GraphSetup")), registration, clientId }
        };
        var form = new StackPanel { Spacing = 14, Children =
        {
            GraphText(Ui.Get("GraphReadOnly")),
            GraphText(Ui.F("GraphDestination", login?.ToString() ?? Ui.Get("LocalWorkspace")))
        }};
        if (configured.Length == 0)
            form.Children.Add(setup);
        else
            form.Children.Add(new Expander
            {
                Header = Ui.Get("GraphCustom"), Content = setup,
                HorizontalAlignment = HorizontalAlignment.Stretch,
                HorizontalContentAlignment = HorizontalAlignment.Stretch
            });
        var dialog = Dialog(Ui.Get("ImportMicrosoftTodo"), form, Ui.Get("GraphSignIn"));
        void Validate() => dialog.IsPrimaryButtonEnabled = MicrosoftTodo.ValidId(clientId.Text);
        clientId.TextChanging += (_, _) => Validate();
        Validate();
        return await dialog.ShowAsync() == ContentDialogResult.Primary && MicrosoftTodo.ValidId(clientId.Text)
            ? clientId.Text.Trim() : null;
    }

    private async Task<T> GraphProgress<T>(ImportLog log, string message, Func<TextBlock, CancellationToken, Task<T>> operation,
        Action<ContentDialog, T>? review = null)
    {
        using var cancel = new CancellationTokenSource();
        var status = GraphText(message);
        var box = new StackPanel { Spacing = 16, Children = { status, new ProgressBar { IsIndeterminate = true } } };
        var dialog = Dialog(Ui.Get("ImportMicrosoftTodo"), box, "");
        dialog.DefaultButton = ContentDialogButton.None;
        bool reading = true;
        var opened = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        dialog.Opened += (_, _) => opened.TrySetResult();
        dialog.CloseButtonClick += (_, _) => log.Write("action=cancel_button");
        dialog.Closing += (_, _) =>
        {
            if (!reading) return;
            log.Write("dialog=closed_during_read");
            cancel.Cancel();
        };
        var showing = dialog.ShowAsync().AsTask();
        try
        {
            // Don't hide or replace the content during the opening animation.
            await Task.WhenAny(opened.Task, showing);
            if (showing.IsCompleted || cancel.IsCancellationRequested) throw new ImportDismissedException();
            var result = await operation(status, cancel.Token);
            cancel.Token.ThrowIfCancellationRequested();
            if (review != null)
            {
                // Keep the modal open across the transition. Closing during review
                // dismisses the preview and must not cancel a completed download.
                reading = false;
                review(dialog, result);
                if (await showing != ContentDialogResult.Primary)
                    throw new ImportDismissedException();
            }
            return result;
        }
        catch (OperationCanceledException) when (cancel.IsCancellationRequested)
        {
            throw new ImportDismissedException();
        }
        catch (OperationCanceledException ex) when (ex is not ImportDismissedException && log.Stage == "sign_in")
        {
            throw new TodoGraphException("GraphTimeout");
        }
        finally
        {
            reading = false;
            if (!showing.IsCompleted && !cancel.IsCancellationRequested) dialog.Hide();
            await showing;
        }
    }

    private async Task ImportSelectedLists(string account, TodoGraph graph, JsonArray available, ImportLog log,
        Func<CancellationToken, Task<TodoGraph>>? authorizeAttachments = null)
    {
        log.Step("choose_lists", $"available={available.Count}");
        if (available.Count == 0)
        {
            log.Write("result=no_lists");
            ImportNotice(Ui.Get("GraphNoLists"), false);
            return;
        }
        var choices = new StackPanel { Name = "GraphChoices", Spacing = 2 };
        foreach (var list in available.Cast<JsonObject>())
        {
            var name = list["displayName"]!.GetValue<string>();
            choices.Children.Add(new CheckBox
            {
                Content = list["isShared"]?.GetValue<bool>() == true ? Ui.F("GraphShared", name) : name,
                IsChecked = true, HorizontalAlignment = HorizontalAlignment.Stretch
            });
        }
        var all = new CheckBox { Name = "GraphAll", IsChecked = true };
        var files = new CheckBox { Content = Ui.Get("GraphIncludeFiles"), IsChecked = true };
        var warning = GraphText(Ui.Get("GraphSkipFiles"));
        warning.Visibility = Visibility.Collapsed;
        files.Unchecked += (_, _) => warning.Visibility = Visibility.Visible;
        files.Checked += (_, _) => warning.Visibility = Visibility.Collapsed;
        var box = new StackPanel { Spacing = 8, Children =
        {
            GraphText(account), all, new ScrollViewer { Content = choices, MaxHeight = 250 }, files, warning
        }};
        var dialog = Dialog(Ui.Get("GraphChoose"), box, Ui.Get("GraphPreview"));
        var checks = choices.Children.Cast<CheckBox>().ToArray();
        bool changing = false;
        void UpdateSelection()
        {
            if (changing) return;
            changing = true;
            int count = checks.Count(check => check.IsChecked == true);
            dialog.IsPrimaryButtonEnabled = count > 0;
            all.IsChecked = count == checks.Length ? true : count == 0 ? false : null;
            all.Content = Ui.F("GraphSelectAll", count, checks.Length);
            changing = false;
        }
        foreach (var check in checks)
        {
            check.Checked += (_, _) => UpdateSelection();
            check.Unchecked += (_, _) => UpdateSelection();
        }
        void ToggleAll(object sender, RoutedEventArgs e)
        {
            if (changing) return;
            changing = true;
            foreach (var check in checks) check.IsChecked = all.IsChecked == true;
            changing = false;
            UpdateSelection();
        }
        all.Checked += ToggleAll;
        all.Unchecked += ToggleAll;
        UpdateSelection();
        if (await dialog.ShowAsync() != ContentDialogResult.Primary)
        {
            log.Write("result=dismissed");
            return;
        }
        var selected = available.Cast<JsonObject>().Where((_, i) => checks[i].IsChecked == true).ToArray();
        bool includeFiles = files.IsChecked == true;
        var denied = new List<MissingAttachment>();
        void AttachmentDenied(int index, System.Net.HttpStatusCode status, JsonObject task)
        {
            if (!denied.Any(item => item.Index == index))
                log.Write($"attachment_denied list={index + 1} http={(int)status}");
            denied.Add(new(index, selected[index]["displayName"]!.GetValue<string>(), task));
        }
        log.Step("download", $"selected={selected.Length} include_files={includeFiles}");
        var (snapshot, preview) = await GraphProgress(log, Ui.Get("GraphReading"), async (status, ct) =>
        {
            int lastList = 0;
            var progress = new Progress<(int Lists, int Tasks)>(p =>
            {
                if (log.Stage != "download" || ct.IsCancellationRequested) return;
                status.Text = Ui.F("GraphProgress", p.Lists, selected.Length, p.Tasks);
                if (p.Lists != lastList || p.Tasks % 100 == 0)
                    log.Write($"lists={p.Lists} tasks={p.Tasks}");
                lastList = p.Lists;
            });
            var data = await log.ReadGraph(graph, () => graph.SnapshotAsync(selected, progress, ct, includeFiles, AttachmentDenied));
            ct.ThrowIfCancellationRequested();
            log.Step("preview", $"attachment_denied_tasks={denied.Count} confirmed_with_files={denied.Count(item => item.HasFiles)}");
            status.Text = Ui.Get("ImportPreparing");
            var preview = await core.Run(new { op = "preview_graph", snapshot = data });
            return (data, preview);
        }, (review, result) =>
        {
            EnableGraphExport(review, result.data, log);
            ReviewWithAttachments(review, Ui.F("LabelWithDetail", "Microsoft To Do", account),
                result.data, result.preview, denied, log, authorizeAttachments);
        });
        if (denied.Any(item => item.Missing) && !EmptyImport(preview["summary"]!)) log.Write("missing_files=accepted");
        await SaveImport(preview, log,
            proof => core.Run(new { op = "confirm_graph", snapshot, proof }));
    }
}
