using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.System;

namespace Dayplify;

// The default WinUI TextBox stretches these template parts to fill the row.
// Center the editor and the placeholder independently at their natural heights.
public sealed partial class CenteredTextBox : TextBox
{
    protected override void OnApplyTemplate()
    {
        base.OnApplyTemplate();
        if (GetTemplateChild("ContentElement") is ScrollViewer editor)
            editor.VerticalAlignment = VerticalAlignment.Center;
        if (GetTemplateChild("PlaceholderTextContentPresenter") is TextBlock placeholder)
        {
            placeholder.TextLineBounds = TextLineBounds.Tight;
            placeholder.VerticalAlignment = VerticalAlignment.Center;
        }
    }
}

public sealed partial class MainWindow
{
    private static string UntitledList => Ui.Get("UntitledList");
    private bool creatingList;
    private sealed record NameEdit(Item Owner, TextBox Box, string Original, string? StepKey = null);
    private NameEdit? nameEdit;
    private bool waitingForTitleFocus;

    private TextBox? composingBox;

    private void CompositionStarted(TextBox sender, TextCompositionStartedEventArgs args)
    {
        composingBox = sender;
        if (sender == EditTitle || sender == EditNotes) saveTimer.Stop();
    }

    private void CompositionEnded(TextBox sender, TextCompositionEndedEventArgs args)
    {
        if (composingBox == sender) composingBox = null;
        if (sender == EditTitle || sender == EditNotes) ScheduleSave();
    }

    private Item? CurrentList => query.Length == 0 ? lists.Find(l => !l.Deleted && l.Id == view) : null;

    private void UpdateListHeading()
    {
        var list = CurrentList;
        bool editingTitle = list != null && nameEdit is { StepKey: null } edit && edit.Owner.Id == list.Id;
        Heading.Visibility = list == null ? Visibility.Visible : Visibility.Collapsed;
        ListHeading.Visibility = list != null && !editingTitle ? Visibility.Visible : Visibility.Collapsed;
        ListTitleEditor.Visibility = editingTitle ? Visibility.Visible : Visibility.Collapsed;
        RenameItem.Visibility = DeleteListItem.Visibility = list != null ? Visibility.Visible : Visibility.Collapsed;
        ListHeadingText.Text = list?.Title ?? "";
        AutomationProperties.SetName(ListHeading, Ui.F("RenameAction", list?.Title));
        ToolTipService.SetToolTip(ListHeading, list == null ? null : Ui.F("ListRenameTip", list.Title));
    }

    private async void NewList(object sender, RoutedEventArgs e) => await Safe(CreateList);

    private Task CreateList() => CreateList(null);

    private async Task CreateList(string? groupId)
    {
        if (creatingList) return;
        LeaveSettings();
        creatingList = true;
        try
        {
            await SaveChanges();
            var fields = new Dictionary<string, object?> { ["title"] = UntitledList };
            if (groupId != null) fields["group"] = groupId;
            var data = await core.Edit(null, fields, "list");
            string id = data["id"]!.ToString();
            await Reload();
            ExpandGroup(groupId);
            await Go(id);
            BeginListRename();
        }
        finally { creatingList = false; }
    }

    private async void RenameList(object sender, RoutedEventArgs e) => await Safe(async () =>
    {
        LeaveSettings();
        if (sender is MenuFlyoutItem { Tag: string id } && (view != id || query.Length > 0))
            await Go(id);
        await SaveChanges();
        BeginListRename();
    });

    private void BeginListRename()
    {
        if (CurrentList is not { } list) return;
        if (Navigation.DisplayMode != NavigationViewDisplayMode.Expanded)
            Navigation.IsPaneOpen = false;
        else if (Navigation.SelectedItem is NavigationViewItem { IsLoaded: true } item)
            item.StartBringIntoView();
        var edit = new NameEdit(list, ListTitleEditor, list.Title);
        nameEdit = edit;
        waitingForTitleFocus = true;
        ListTitleEditor.MaxLength = Math.Max(100, list.Title.Length);
        ListTitleEditor.Text = list.Title;
        UpdateListHeading();
        // Let the originating flyout or navigation pane finish restoring focus.
        DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () =>
        {
            if (!ReferenceEquals(nameEdit, edit) || CurrentList?.Id != list.Id) return;
            ListTitleEditor.Focus(FocusState.Programmatic);
            waitingForTitleFocus = false;
            ListTitleEditor.SelectAll();
        });
    }

    private void StepTitleFocused(object sender, RoutedEventArgs e)
    {
        if (sender is not TextBox { Tag: string key } box || nameEdit?.Box == box ||
            tasks.Find(t => t.Id == selection) is not { } task)
            return;
        if (task.Fields[key]?["title"] is not { } text)
        {
            // A deleted step cannot start a rename. Remove its stale editor
            // before the user enters text that LostFocus would never save.
            RenderChildren(task);
            Message(Ui.Get("StepRemoved"));
            return;
        }
        // A note save can already hold the gate when focus moves to a stale
        // step. Show the title whose revision will guard the rename. Preserve
        // an in-flight local rename when its row still matches the model.
        bool stale = box.DataContext is StepRow row && row.Revision != task.Heads[key]?.ToString();
        if ((stale || saveGate.CurrentCount != 0) && box.Text != text.ToString())
            box.Text = text.ToString();
        ObserveDisplayedStep(task, box);
        nameEdit = new NameEdit(task, box, box.Text, key);
    }

    private static void ObserveDisplayedStep(Item task, TextBox box)
    {
        // Inline renames leave the checkbox in place. A concurrent toggle
        // must still prevent deleting a step with an unseen completion state.
        if (box.DataContext is StepRow row && task.Fields[row.Key] is { } step &&
            step["title"]!.ToString() == box.Text && step["done"]!.GetValue<bool>() == row.Done)
            row.Revision = task.Heads[row.Key]!.ToString();
    }

    private async void WorkspaceTapped(object sender, TappedRoutedEventArgs e)
    {
        // A tap on the empty list background need not move keyboard focus.
        if (nameEdit is not { StepKey: null } || waitingForTitleFocus) return;
        for (var node = e.OriginalSource as DependencyObject; node is UIElement;
             node = Microsoft.UI.Xaml.Media.VisualTreeHelper.GetParent(node))
            if (node == ListTitleEditor || node == ListHeading) return;
        await Safe(() => SaveChanges());
    }

    private async void NameLostFocus(object sender, RoutedEventArgs e)
    {
        if (closingDetails && nameEdit?.StepKey != null) return;
        // A previous LostFocus may be queued when the same title box is reopened.
        if (ReferenceEquals(sender, ListTitleEditor) && waitingForTitleFocus) return;
        if (sender is TextBox box && nameEdit?.Box == box && box.FocusState == FocusState.Unfocused)
            await Safe(() => SaveChanges());
    }

    private async void NameKey(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key is not (VirtualKey.Enter or VirtualKey.Escape) || sender is not TextBox box || box == composingBox || nameEdit?.Box != box)
            return;
        e.Handled = true;
        await Safe(() => EndNameEdit(e.Key == VirtualKey.Escape));
    }

    private async Task EndNameEdit(bool cancel)
    {
        if (nameEdit is not { } edit) return;
        if (cancel) edit.Box.Text = edit.Original;
        var save = SaveChanges();
        if (edit.StepKey != null)
            StepInput.Focus(FocusState.Keyboard);
        else if (cancel)
            ListHeading.Focus(FocusState.Keyboard);
        else
            Entry.Focus(FocusState.Keyboard);
        await save;
    }

    private async Task SaveName(NameEdit edit, string title)
    {
        var changes = new Dictionary<string, object?>();
        if (edit.StepKey is string key)
        {
            var step = edit.Owner.Fields[key]!.DeepClone();
            step["title"] = title;
            changes[key] = step;
        }
        else
            changes["title"] = title;

        try
        {
            await core.Run(new
            {
                op = "edit", kind = edit.StepKey == null ? "list" : "task",
                id = edit.Owner.Id, changes, expected = edit.Owner.Heads
            });
        }
        catch
        {
            if (nameEdit == null && (edit.StepKey == null ? CurrentList?.Id : selection) == edit.Owner.Id)
            {
                nameEdit = edit;
                if (edit.StepKey == null) UpdateListHeading();
                edit.Box.Focus(FocusState.Programmatic);
            }
            throw;
        }
        await Reload();
        if (edit.StepKey == null && selection != null)
            UpdateListChoices(SelectedList);
        else if (edit.StepKey != null && tasks.Find(t => t.Id == edit.Owner.Id) is { } task)
            ObserveDisplayedStep(task, edit.Box);
    }
}
