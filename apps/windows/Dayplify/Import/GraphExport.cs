using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.Windows.Storage.Pickers;

namespace Dayplify;

public sealed partial class MainWindow
{
    // The import receipt counts only new items. The file contains the entire
    // selection, including previously imported tasks and any recovered files.
    private static string ExportDescription(JsonObject snapshot)
    {
        var lists = snapshot["value"]!.AsArray();
        int tasks = 0, files = 0;
        bool incomplete = false;
        foreach (var list in lists)
        {
            foreach (var task in list!["tasks"]!.AsArray())
            {
                tasks++;
                if (task!["attachments"] is JsonArray attachments)
                    files += attachments.Count;
                else if (task["hasAttachments"]?.GetValueKind() != System.Text.Json.JsonValueKind.False)
                    incomplete = true;
            }
        }
        var description = Ui.F("GraphExportInfo", lists.Count, tasks, files);
        return incomplete ? description + " " + Ui.Get("GraphExportIncomplete") : description;
    }

    private async Task<string?> ChooseGraphDestination()
    {
        if (App.IsAutomated) return Path.Combine(App.DataRoot, "Microsoft To Do.json");
        var picker = new FileSavePicker(AppWindow.Id)
        {
            SettingsIdentifier = "Dayplify.GraphExport",
            Title = Ui.Get("GraphExport").TrimEnd('…'),
            ShowOverwritePrompt = true,
            SuggestedFileName = $"Microsoft To Do {DateTime.Now:yyyy-MM-dd HHmmss}",
            SuggestedStartLocation = PickerLocationId.DocumentsLibrary
        };
        picker.FileTypeChoices.Add("Microsoft To Do JSON", new List<string> { ".json" });
        picker.DefaultFileExtension = ".json";
        return (await picker.PickSaveFileAsync())?.Path;
    }

    // Wire up once per review. Recovery can rebuild the contents several times
    // while retaining the dialog and the same mutable snapshot.
    private void EnableGraphExport(ContentDialog dialog, JsonObject snapshot, ImportLog log)
    {
        bool saving = false;
        dialog.SecondaryButtonText = Ui.Get("GraphExport");
        dialog.Closing += (_, args) => { if (saving) args.Cancel = true; };
        dialog.SecondaryButtonClick += async (_, args) =>
        {
            args.Cancel = true;
            if (saving || dialog.Content is not ScrollViewer scroll ||
                FindChild<TextBlock>(scroll, "GraphExportStatus") is not { } status) return;
            bool canConfirm = dialog.IsPrimaryButtonEnabled;
            saving = true;
            dialog.IsPrimaryButtonEnabled = dialog.IsSecondaryButtonEnabled = scroll.IsEnabled = false;
            try
            {
                var path = await ChooseGraphDestination();
                if (path == null)
                {
                    log.Write("export=cancelled");
                    return;
                }
                status.Text = Ui.Get("GraphExportSaving");
                status.Visibility = Visibility.Visible;
                scroll.ChangeView(null, 0, null, true);
                await core.Run(new { op = "export_graph", snapshot, path });
                status.Text = Ui.F("GraphExportSaved", path);
                log.Write("export=saved");
            }
            catch (Exception ex)
            {
                log.Write($"export=failed type={ex.GetType().Name}");
                status.Text = Ui.Get("GraphExportFailed");
                status.Visibility = Visibility.Visible;
                scroll.ChangeView(null, 0, null, true);
            }
            finally
            {
                saving = false;
                dialog.IsPrimaryButtonEnabled = canConfirm;
                dialog.IsSecondaryButtonEnabled = scroll.IsEnabled = true;
            }
        };
    }
}
