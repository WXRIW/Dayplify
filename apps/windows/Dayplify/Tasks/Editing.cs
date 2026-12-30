using System.Globalization;
using System.Text.Json.Nodes;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Input;
using Windows.System;
using Microsoft.Windows.Storage.Pickers;

namespace Dayplify;

public sealed partial class MainWindow
{
    private JsonObject? editHeads;
    private string? SelectedList => (EditList.SelectedItem as ListChoice)?.Id;
    private DetailDraft? before;
    private static string? DateText(DateTimeOffset? date) => date?.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);
    // At the first representable date, local midnight can precede UTC year 1.
    private static DateTimeOffset CalendarDay(DateTime day) => day.Date == DateTime.MinValue
        ? DateTimeOffset.MinValue.ToLocalTime() : new DateTimeOffset(day.Date);
    private static DateTimeOffset? Parsed(string? date)
    {
        if (DateTime.TryParseExact(date, "yyyy-MM-dd", CultureInfo.InvariantCulture, DateTimeStyles.None, out var day))
            return CalendarDay(day);
        return DateTimeOffset.TryParse(date, CultureInfo.InvariantCulture, DateTimeStyles.None, out var d) ? d.ToLocalTime() : null;
    }

    private ContentDialog Dialog(string title, object content, string primary) => new()
    {
        Title = title,
        Content = content,
        PrimaryButtonText = primary,
        CloseButtonText = Ui.Get("Cancel"),
        DefaultButton = ContentDialogButton.Primary,
        XamlRoot = Shell.XamlRoot,
        RequestedTheme = Shell.ActualTheme
    };
    private void SearchChanged(AutoSuggestBox sender, AutoSuggestBoxTextChangedEventArgs e)
    {
        if (!ready)
            return;
        if (e.Reason == AutoSuggestionBoxTextChangeReason.UserInput)
            LeaveSettings();
        query = sender.Text.Trim();
        Render();
    }
    private bool reversed;

    private void SortLayoutChanged(object sender, SizeChangedEventArgs e) => UpdateSortLayout();

    private void UpdateSortLayout()
    {
        if (order == 0) return;
        // The title always measures against the full area before the header actions.
        // Moving the sort controls must not change the width used to decide if they fit.
        var inline = Workspace.ActualWidth >= 480 && ListTitleEditor.Visibility != Visibility.Visible &&
            TitleContent.ActualWidth + ListHeader.ColumnSpacing + SortIndicator.ActualWidth <= TitleArea.ActualWidth;
        int row = inline ? 0 : 2;
        if (Grid.GetRow(SortIndicator) == row) return;
        Grid.SetRow(SortIndicator, row);
        Grid.SetColumnSpan(SortIndicator, inline ? 1 : 2);
        SortIndicator.HorizontalAlignment = inline ? HorizontalAlignment.Right : HorizontalAlignment.Left;
        SortIndicator.Margin = inline ? new Thickness(0) : new Thickness(4, 8, 4, 0);
    }

    private void ChangeOrder(object sender, RoutedEventArgs e)
    {
        order = int.Parse(KeyOf(sender), CultureInfo.InvariantCulture);
        reversed = false;
        SortIndicator.Visibility = order == 0 ? Visibility.Collapsed : Visibility.Visible;
        OrderText.Text = Ui.F("SortOrder", ((RadioMenuFlyoutItem)sender).Text);
        AutomationProperties.SetName(ReverseOrderButton, OrderText.Text);
        ToolTipService.SetToolTip(OrderText, order switch
        {
            1 => Ui.Get("SortedByImportance"),
            2 => Ui.Get("SortedByDueDate"),
            3 => Ui.Get("SortedAlphabetically"),
            _ => null
        });
        OrderArrow.Glyph = "\uE74B";
        Render();
        UpdateSortLayout();
    }

    private void ReverseOrder(object sender, RoutedEventArgs e)
    {
        reversed = !reversed;
        OrderArrow.Glyph = reversed ? "\uE74A" : "\uE74B";
        Render();
    }

    private void ClearOrder(object sender, RoutedEventArgs e)
    {
        var initial = (RadioMenuFlyoutItem)SortMenu.Items[0];
        initial.IsChecked = true;
        ChangeOrder(initial, e);
        MoreButton.Focus(FocusState.Programmatic);
    }
    private async Task<string?> SetDeleted(string kind, string id, bool deleted, object expected)
    {
        var result = await core.Run(new { op = "set_deleted", kind, id, deleted, expected });
        if (result["event"] is JsonNode revision) return revision.GetValue<string>();
        await Reload();
        Message(Ui.Get("DeletionChanged"));
        return null;
    }

    private async Task UndoDeletion(string kind, string id, string revision)
    {
        // A later restore and delete can leave the same item in the trash
        // again. Undo only the exact change that produced this button.
        if (await SetDeleted(kind, id, false, new { deleted = revision }) == null) return;
        await Reload();
        if (kind == "list") await Go(id);
    }

    private async void DeleteList(object sender, RoutedEventArgs e) => await Safe(async () =>
    {
        var id = view;
        await SaveChanges();
        if (CurrentList is not { } list || list.Id != id) return;
        if (await Dialog(Ui.Get("DeleteList"), Ui.F("DeleteListPrompt", list.Title), Ui.Get("Delete")).ShowAsync() != ContentDialogResult.Primary)
            return;
        var revision = await SetDeleted("list", id, true, list.Heads);
        if (revision == null) return;
        if (view == id)
        {
            await Go("all");
            // Deleting a list doesn't choose a new destination for its draft.
            quickNeedsList = HasQuickDraft;
        }
        await Reload();
        Message(Ui.Get("MovedToRecentlyDeleted"), undo: () => UndoDeletion("list", id, revision));
    });
    private async void EntryKey(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key == VirtualKey.Enter && !ReferenceEquals(sender, composingBox))
        {
            e.Handled = true;
            await Safe(CreateTask);
        }
    }
    private async void AddTask(object sender, RoutedEventArgs e) => await Safe(CreateTask);
    private bool quickNeedsList;
    private long quickTitleRevision, stepInputRevision;
    private bool HasQuickDraft => !string.IsNullOrWhiteSpace(Entry.Text) || quickDue != null || quickAlarm != null;
    private void ClearQuickListWarning()
    {
        if (!quickNeedsList) return;
        quickNeedsList = false;
        if (Notice.Message == Ui.Get("QuickListUnavailable")) Notice.IsOpen = false;
    }

    // The detail save gate does not cover quick add or the new step write.
    // Keep both visible to window close until each submitted action finishes.
    private readonly HashSet<Task> submissions = [];
    private async Task TrackSubmission(Task action)
    {
        submissions.Add(action);
        try { await action; }
        finally { submissions.Remove(action); }
    }

    private Task CreateTask() => TrackSubmission(SubmitTask());
    private async Task SubmitTask()
    {
        var title = Entry.Text.Trim();
        if (!AddButton.IsEnabled || title.Length == 0)
        {
            Entry.Focus(FocusState.Keyboard);
            return;
        }
        if (quickNeedsList)
        {
            var warning = Ui.Get("QuickListUnavailable");
            // Pressing Enter before the deletion notice expires must leave
            // its Undo button available to recover the original destination.
            if (Notice.IsOpen && Notice.ActionButton is Button &&
                (Notice.Message == Ui.Get("MovedToRecentlyDeleted") || Notice.Message == warning))
                Notice.Message = warning;
            else Message(warning, error: true);
            Entry.Focus(FocusState.Keyboard);
            return;
        }
        AddButton.IsEnabled = false;
        try
        {
            var changes = new Dictionary<string, object?> { ["title"] = title, ["list"] = lists.Any(x => x.Id == view) ? view : "inbox" };
            if (view == "today")
                changes["day"] = Today;
            if (view == "star")
                changes["star"] = true;
            string? quickDate = DateText(quickDue);
            if (quickAlarm != null)
                changes["remind"] = quickAlarm.Value.ToUniversalTime().ToString("O");
            if (quickDate != null || (view == "planned" && quickAlarm == null))
                changes["due"] = quickDate ?? Today;
            var submittedTitle = quickTitleRevision;
            var submittedDue = quickDueRevision;
            var submittedAlarm = quickAlarmRevision;
            await core.Edit(null, changes);
            if (quickTitleRevision == submittedTitle)
                Entry.Text = "";
            // A date picked during the write belongs to the next submission,
            // even when the user picked the very same date again.
            if (quickDueRevision == submittedDue) quickDue = null;
            if (quickAlarmRevision == submittedAlarm) quickAlarm = null;
            UpdateSchedule();
            await Reload();
            Entry.Focus(FocusState.Keyboard);
        }
        finally { AddButton.IsEnabled = true; }
    }
    private sealed record DetailDraft(string Title, string Notes, string? List, string? Due, string? Reminder);

    private DetailDraft Draft() => new(EditTitle.Text, EditNotes.Text, SelectedList,
        DateText(editDue), editAlarm?.ToUniversalTime().ToString("O"));

    private bool DetailDirty => selection != null && before != null && before != Draft();
    private bool HasPendingEdits => nameEdit != null || DetailDirty || saveGate.CurrentCount == 0;
    private readonly SemaphoreSlim saveGate = new(1, 1);
    private readonly DispatcherTimer saveTimer = new() { Interval = TimeSpan.FromMilliseconds(500) };

    private void ScheduleSave()
    {
        saveTimer.Stop();
        if (DetailDirty && composingBox != EditTitle && composingBox != EditNotes) saveTimer.Start();
    }

    private void DetailTextChanged(object sender, TextChangedEventArgs e) => ScheduleSave();
    private void DetailListChanged(object sender, SelectionChangedEventArgs e) => ScheduleSave();

    private async void DetailLostFocus(object sender, RoutedEventArgs e)
    {
        if (!closingDetails && DetailDirty) await Safe(() => SaveChanges());
    }

    private async void DetailTitleKey(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key != VirtualKey.Enter || composingBox == EditTitle) return;
        e.Handled = true;
        await Safe(() => SaveChanges());
    }

    private async Task SaveChanges(bool automatic = false)
    {
        // End a rename before hiding the editor fires LostFocus again. A delayed
        // note save must never end a list or step rename in progress.
        var name = automatic ? null : nameEdit;
        string title = name?.Box.Text ?? "";
        if (name != null)
        {
            nameEdit = null;
            // Cancel and blur must keep an imported name verbatim.
            if (title != name.Original) title = title.Trim();
            if (title.Length == 0) title = name.Original;
            name.Box.Text = title;
            if (name.StepKey == null) UpdateListHeading();
        }

        await saveGate.WaitAsync();
        try
        {
            if (name != null && title != name.Original)
                await SaveName(name, title);
            do
            {
                await SaveTaskChanges(automatic);
            } while (!automatic && DetailDirty);
        }
        finally { saveGate.Release(); }
    }

    private async Task SaveTaskChanges(bool automatic)
    {
        if (automatic && (composingBox == EditTitle || composingBox == EditNotes)) return;
        if (selection is not string id || before == null || editHeads == null || !DetailDirty)
            return;
        if (string.IsNullOrWhiteSpace(EditTitle.Text))
        {
            if (automatic) return;
            EditTitle.Text = before.Title;
        }
        if (!automatic && EditTitle.Text != EditTitle.Text.Trim()) EditTitle.Text = EditTitle.Text.Trim();
        var draft = Draft();
        var fields = new Dictionary<string, object?>();
        if (draft.Title.Trim() != before.Title.Trim()) fields["title"] = draft.Title.Trim();
        if (draft.Notes != before.Notes) fields["notes"] = draft.Notes.ReplaceLineEndings("\n");
        if (draft.List != before.List) fields["list"] = draft.List ?? before.List;
        if (draft.Due != before.Due) fields["due"] = draft.Due;
        if (draft.Reminder != before.Reminder) fields["remind"] = draft.Reminder;
        if (fields.Count != 0)
        {
            await core.Run(new
            {
                op = "edit", kind = "task", id, changes = fields, expected = editHeads
            });
            await Reload();
            if (selection != id || editHeads == null) return;
            draft = RefreshSavedFields(tasks.First(t => t.Id == id), draft, editHeads);
        }
        // A keystroke that arrived during the write belongs to the next save.
        before = draft;
        if (DetailDirty) ScheduleSave();
    }

    private DetailDraft RefreshSavedFields(Item latest, DetailDraft saved, JsonObject observed)
    {
        var current = Draft();
        // Another window can change an unrelated field while we save. Only
        // acknowledge its revision if the editor actually shows that value.
        bool Refresh(string key, bool matches, bool canReplace)
        {
            if (!matches && !canReplace) return false;
            if (latest.Heads[key] is { } head) observed[key] = head.DeepClone();
            else observed.Remove(key);
            return !matches;
        }

        if (Refresh("title", latest.Title.Trim() == saved.Title.Trim(),
            current.Title == saved.Title && composingBox != EditTitle))
        {
            EditTitle.Text = latest.Title;
            saved = saved with { Title = EditTitle.Text };
        }
        var notes = latest.Text("notes") ?? "";
        if (Refresh("notes", notes.ReplaceLineEndings("\n") == saved.Notes.ReplaceLineEndings("\n"),
            current.Notes == saved.Notes && composingBox != EditNotes))
        {
            EditNotes.Text = notes;
            saved = saved with { Notes = EditNotes.Text };
        }
        if (Refresh("list", latest.List == saved.List, current.List == saved.List))
        {
            UpdateListChoices(latest.List);
            saved = saved with { List = SelectedList };
        }
        if (Refresh("due", latest.Text("due") == saved.Due, current.Due == saved.Due))
        {
            editDue = Parsed(latest.Text("due"));
            saved = saved with { Due = DateText(editDue) };
        }
        var alarm = Parsed(latest.Text("remind"));
        var reminder = alarm?.ToUniversalTime().ToString("O");
        if (Refresh("remind", reminder == saved.Reminder, current.Reminder == saved.Reminder))
        {
            editAlarm = alarm;
            saved = saved with { Reminder = reminder };
        }
        UpdateSchedule();
        return saved;
    }

    private void UpdateListChoices(string? selected)
    {
        var choices = new List<ListChoice> { new("inbox", Ui.Get("Tasks"), Ui.Get("Tasks"), null) };
        choices.AddRange(lists.Where(l => !l.Deleted).Select(l => new ListChoice(l.Id, l.Title, l.ListLabel, l.ListEmoji)));
        EditList.ItemsSource = choices;
        EditList.SelectedIndex = Math.Max(0, choices.FindIndex(l => l.Id == selected));
    }

    private async Task OpenDetails(Item t)
    {
        await SaveChanges();
        t = tasks.First(item => item.Id == t.Id);
        bool sameTask = selection == t.Id;
        before = null;
        pendingDetailRefresh = null;
        selection = t.Id;
        editHeads = t.Heads.DeepClone().AsObject();
        UpdateListChoices(t.List);
        // A background sync of unrelated tasks must not reset the caret or undo stack.
        if (!sameTask || EditTitle.Text != t.Title) EditTitle.Text = t.Title;
        var notes = t.Text("notes") ?? "";
        if (!sameTask || EditNotes.Text.ReplaceLineEndings("\n") != notes.ReplaceLineEndings("\n"))
            EditNotes.Text = notes;
        editDue = Parsed(t.Text("due"));
        editAlarm = Parsed(t.Text("remind"));
        RefreshDetailActions(t);
        if (!sameTask)
        {
            EditTitle.ClearUndoRedoHistory();
            EditNotes.ClearUndoRedoHistory();
            StepInput.Text = "";
            StepInput.ClearUndoRedoHistory();
            DetailScroll.ChangeView(null, 0.0, null, true);
        }
        before = Draft();
        Split.IsPaneOpen = true;
        RenderChildren(t);
        Rows.SelectedItem = Rows.Items.OfType<TaskRow>().FirstOrDefault(r => r.Id == t.Id);
    }
    private void RefreshDetailActions(Item t)
    {
        DayActionButton.Tag = RemoveFromDay.Tag = DetailDone.Tag = DetailStar.Tag = t.Id;
        var inDay = MyDay(t);
        DayActionButton.Visibility = inDay ? Visibility.Collapsed : Visibility.Visible;
        DayAdded.Visibility = RemoveFromDay.Visibility = inDay ? Visibility.Visible : Visibility.Collapsed;
        DetailDone.IsChecked = t.Done;
        var createdAt = DateTimeOffset.FromUnixTimeMilliseconds(t.Created).ToLocalTime();
        var created = Ui.F("CreatedOn", Ui.DetailDate(createdAt));
        Created.Text = t.CompletedAt is { } completed
            ? created + "\n" + Ui.F("CompletedOn", Ui.DetailDate(completed.ToLocalTime()))
            : created;
        UpdateSchedule();
        DetailStar.IsChecked = t.Star;
        ToolTipService.SetToolTip(DetailStar, TaskRow.StarLabel(t.Star));
        AutomationProperties.SetName(DetailStar, TaskRow.StarLabel(t.Star));
        ToolTipService.SetToolTip(DetailDone, TaskRow.CompletionHint(t.Done));
        AutomationProperties.SetName(DetailDone, TaskRow.CompletionLabel(t.Done));
    }
    private void PaneClosing(SplitView sender, SplitViewPaneClosingEventArgs args)
    {
        if (selection == null) return;
        // WinUI can deliver the overlay's light dismiss after layout is
        // already inline. Explicit closes clear selection before hiding it.
        if (sender.DisplayMode == SplitViewDisplayMode.Inline || detailLayoutSize != AppWindow.ClientSize)
        {
            args.Cancel = true;
            return;
        }
        if (HasPendingEdits)
        {
            args.Cancel = true;
            DispatcherQueue.TryEnqueue(async () => await Safe(FinishDetails));
            return;
        }
        ClearSelection();
    }

    private void ClearSelection()
    {
        saveTimer.Stop();
        pendingDetailRefresh = null;
        selection = null;
        editHeads = null;
        before = null;
        Split.IsPaneOpen = false;
        Rows.SelectedItem = null;
    }

    private bool closingDetails;
    private async Task FinishDetails()
    {
        if (closingDetails || selection is not string id) return;
        closingDetails = true;
        try
        {
            await SaveChanges();
            if (selection == id && !HasPendingEdits) ClearSelection();
        }
        catch (Exception ex) when (selection == id && HasPendingEdits && nameEdit is not { StepKey: null })
        {
            // A conflicting revision cannot be saved by retrying. Allow the
            // user to copy the draft or explicitly discard it and reopen.
            saveTimer.Stop();
            if (!await ConfirmDiscard(ex, "DiscardChangesAndClose") || selection != id) return;
            nameEdit = null;
            ClearSelection();
            await Reload();
        }
        finally { closingDetails = false; }
    }

    private async void CloseDetails(object sender, RoutedEventArgs e) => await Safe(FinishDetails);
    private async void DeleteTask(object sender, RoutedEventArgs e) => await Safe(async () =>
    {
        if (selection is not string id)
            return;
        await SaveChanges();
        if (selection != id || editHeads == null) return;
        var revision = await SetDeleted("task", id, true, editHeads);
        if (revision == null) return;
        if (selection == id && !HasPendingEdits) ClearSelection();
        await Reload();
        Message(Ui.Get("TaskMovedToRecentlyDeleted"), undo: () => UndoDeletion("task", id, revision));
    });

    private async void StepKey(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key == VirtualKey.Enter && !ReferenceEquals(sender, composingBox))
        {
            e.Handled = true;
            await Safe(CreateStep);
        }
    }
    private async void AddStep(object sender, RoutedEventArgs e) => await Safe(CreateStep);
    private Task CreateStep() => TrackSubmission(SubmitStep());
    private async Task SubmitStep()
    {
        var text = StepInput.Text.Trim();
        if (selection is not string id || !AddStepButton.IsEnabled) return;
        if (text.Length == 0)
        {
            StepInput.Focus(FocusState.Keyboard);
            return;
        }
        // The button and Enter key can submit the same input while the write is pending.
        AddStepButton.IsEnabled = false;
        try
        {
            var submittedStep = stepInputRevision;
            await SaveChanges();
            await core.Field(id, "step:" + Guid.NewGuid(), new
            {
                title = text,
                done = false,
                created = DateTimeOffset.Now.ToUnixTimeMilliseconds()
            });
            if (selection == id && stepInputRevision == submittedStep) StepInput.Text = "";
            await RefreshChildren(id);
            if (selection == id) StepInput.Focus(FocusState.Keyboard);
        }
        finally { AddStepButton.IsEnabled = true; }
    }
    private async Task RefreshChildren(string id)
    {
        await Reload();
        if (id == selection)
            RenderChildren(tasks.First(t => t.Id == id));
    }
    private void RenderChildren(Item item)
    {
        var steps = item.Children("step").OrderBy(s => s.Value["created"]?.GetValue<long>())
            .Select(s => new StepRow(s.Key, s.Value["title"]!.ToString(), s.Value["done"]!.GetValue<bool>())
            {
                Revision = item.Heads[s.Key]!.ToString()
            }).ToList();
        Steps.ItemsSource = steps;
        StepInput.PlaceholderText = steps.Count == 0 ? Ui.Get("AddStep") : Ui.Get("NextStep");
        ToolTipService.SetToolTip(StepInput, StepInput.PlaceholderText);
        RenderFiles(item);
        History.ItemsSource = item.Conflicts.Reverse().Where(x => x?["field"]?.ToString() is "title" or "notes")
            .Select(x => new HistoryRow(x!["field"]!.ToString(), x["value"]?.ToString() ?? "")).ToList();
        History.Visibility = History.Items.Count == 0 ? Visibility.Collapsed : Visibility.Visible;
    }

    private void RenderFiles(Item item)
    {
        FileList.ItemsSource = item.Children("file").Select(p =>
        {
            // Only hashes verified by the current workspace's core snapshot are local.
            var hash = p.Value["hash"]!.ToString();
            var path = cached.Contains(hash) ? Path.Combine(core.Root, "files", hash) : null;
            return new FileRow(p.Key, p.Value["name"]!.ToString(), p.Value["size"]!.GetValue<long>(), path);
        }).ToList();
        FileList.Visibility = FileList.Items.Count == 0 ? Visibility.Collapsed : Visibility.Visible;
    }

    private async void ChangeStep(object sender, RoutedEventArgs e) => await Safe(async () =>
    {
        if (selection is not string id)
            return;
        var key = KeyOf(sender);
        var done = ((CheckBox)sender).IsChecked == true;
        await SaveChanges();
        // The whole step is a single field. Merge a toggle with the latest
        // name and guard against another edit between this read and write.
        var snapshot = await core.Run(new { op = "snapshot" });
        var latest = snapshot["tasks"]!.AsArray().FirstOrDefault(t => t!["id"]!.ToString() == id);
        if (latest?["fields"]?[key] is not JsonObject step || step["done"]!.GetValue<bool>() == done)
        {
            LoadSnapshot(snapshot);
            if (selection == id && tasks.Find(t => t.Id == id) is { } item) RenderChildren(item);
            return;
        }
        step["done"] = done;
        try
        {
            await core.Run(new
            {
                op = "edit", kind = "task", id,
                changes = new Dictionary<string, object?> { [key] = step }, expected = latest["heads"]
            });
            if (done) TaskHaptics.Pulse();
        }
        finally { await RefreshChildren(id); }
    });

    private async void RemoveStep(object sender, RoutedEventArgs e) => await Safe(async () =>
    {
        if (selection is not string id || ((Button)sender).DataContext is not StepRow row)
            return;
        await SaveChanges();
        if (selection != id) return;
        // The task model may have been reloaded while this row still shows
        // an older step. Delete only the revision the user has seen.
        var revision = row.Revision;
        try
        {
            await core.Run(new
            {
                op = "edit", kind = "task", id,
                changes = new Dictionary<string, object?> { [row.Key] = null },
                expected = new Dictionary<string, string> { [row.Key] = revision }
            });
        }
        catch (InvalidOperationException)
        {
            await RefreshChildren(id);
            if (tasks.Find(t => t.Id == id)?.Heads[row.Key]?.ToString() == revision) throw;
            Message(Ui.Get("StepChanged"));
            return;
        }
        await RefreshChildren(id);
    });

    private async Task<JsonObject?> CurrentFile(string id, string key)
    {
        // Another window can remove a reference while the bytes remain cached.
        // Recheck both the task and its local copy before opening either dialog.
        await Reload();
        if (selection != id) return null;
        var task = tasks.Find(t => t.Id == id);
        if (task?.Fields[key] is JsonObject file) return file;
        // Reload can leave a deleted attachment on screen. Only refresh files
        // so a step rename in the same pane keeps its editor and draft.
        if (task != null) RenderFiles(task);
        Message(Ui.Get("AttachmentRemoved"));
        return null;
    }

    private async Task<JsonObject?> FileForSave(string id, string key)
    {
        var file = await CurrentFile(id, key);
        if (file == null || login != null || cached.Contains(file["hash"]!.ToString())) return file;
        Message(Ui.Get("LocalAttachmentUnavailable"));
        return null;
    }

    private async void DownloadFile(object sender, RoutedEventArgs e) => await Safe(async () =>
    {
        if (selection is not string id || await FileForSave(id, KeyOf(sender)) is not { } file)
            return;
        await SaveAttachment(file["name"]!.ToString(), file["hash"]!.ToString());
    });

    private async void RemoveFile(object sender, RoutedEventArgs e) => await Safe(async () =>
    {
        if (selection is not string id)
            return;
        var key = KeyOf(sender);
        if (await CurrentFile(id, key) is not { } file) return;
        var name = file["name"]!.ToString();
        if (await Dialog(Ui.Get("DeleteFile"), Ui.F("DeleteFilePrompt", name), Ui.Get("Delete")).ShowAsync() != ContentDialogResult.Primary)
            return;
        await core.Field(id, key, null);
        await RefreshChildren(id);
    });

    private async void PreviewVersion(object sender, RoutedEventArgs e) => await Safe(async () =>
    {
        if (((FrameworkElement)sender).DataContext is not HistoryRow version)
            return;
        var preview = new TextBox { Text = version.Value, IsReadOnly = true, AcceptsReturn = true, MaxHeight = 280, TextWrapping = TextWrapping.Wrap };
        if (await Dialog(Ui.Get("EarlierVersions"), preview, Ui.Get("UseThisVersion")).ShowAsync() == ContentDialogResult.Primary)
            (version.Field == "notes" ? EditNotes : EditTitle).Text = version.Value;
    });

    private async void Attach(object sender, RoutedEventArgs e) => await Safe(async () =>
    {
        if (selection is not string id)
            return;
        var paths = await PickAttachments(recovery: false);
        if (paths.Length > 0 && selection == id)
            await AddAttachments(id, paths);
    });

    private async Task<string[]> PickAttachments(bool recovery)
    {
        var picker = new FileOpenPicker(AppWindow.Id)
        {
            SettingsIdentifier = recovery ? "Dayplify.RecoverAttachments" : "Dayplify.Attach",
            Title = Ui.Get(recovery ? "GraphAddLocalFiles" : "AddFile").TrimEnd('…')
        };
        picker.FileTypeChoices.Add(Ui.Get("AllFiles"), ["*"]);
        picker.FileTypeChoices.Add(Ui.Get("PictureFiles"), [".png", ".jpg", ".jpeg", ".gif", ".bmp", ".webp", ".heic", ".tif", ".tiff"]);
        picker.FileTypeChoices.Add(Ui.Get("DocumentFiles"), [".pdf", ".docx", ".xlsx", ".pptx", ".txt", ".md"]);
        var files = await picker.PickMultipleFilesAsync();
        return files?.Select(file => file.Path).ToArray() ?? [];
    }

    private async Task AddAttachments(string id, params string[] paths)
    {
        if (paths.Length == 0) return;
        List<string> failures = [];
        try
        {
            // The core commits each file separately. Keep memory bounded and refresh once.
            foreach (var path in paths)
            {
                try { await core.Run(new { op = "attach", id, path }); }
                catch (InvalidOperationException ex)
                {
                    failures.Add(Ui.F("AttachmentFailure", Path.GetFileName(path), ex.Message));
                }
            }
        }
        finally { await RefreshChildren(id); }
        if (failures.Count > 0)
            Message(Ui.F("AttachmentFailures", failures.Count, paths.Length, failures[0]), error: true);
    }

    private async Task SaveAttachment(string name, string hash)
    {
        var ext = Path.GetExtension(name);
        var picker = new FileSavePicker(AppWindow.Id)
        {
            SettingsIdentifier = "Dayplify.SaveAttachment",
            Title = Ui.Get("SaveAs"),
            SuggestedFileName = Path.GetFileNameWithoutExtension(name),
            DefaultFileExtension = ext.Length > 1 ? ext : ".bin",
            ShowOverwritePrompt = true
        };
        picker.FileTypeChoices.Add(Ui.Get("Attachment"), [picker.DefaultFileExtension]);
        if (await picker.PickSaveFileAsync() is not { } file)
            return;
        var session = await SavedSession();
        if (session == null && !cached.Contains(hash))
            throw new InvalidDataException(Ui.Get("InvalidProfile"));
        await core.Export(hash, file.Path, session);
        if (selection is string id)
            await RefreshChildren(id);
        Message(Ui.Get("AttachmentSaved"));
    }
}
