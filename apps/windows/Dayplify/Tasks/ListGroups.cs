using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Windows.ApplicationModel.DataTransfer;

namespace Dayplify;

public sealed partial class MainWindow
{
    private async void NewGroup(object sender, RoutedEventArgs e) => await Safe(() => EditGroup(null));

    private async Task EditGroup(Item? group, Item? moveList = null)
    {
        LeaveSettings();
        await SaveChanges();
        var name = new TextBox
        {
            PlaceholderText = Ui.Get("GroupName"), Text = group?.Title ?? "",
            MaxLength = Math.Max(100, group?.Title.Length ?? 0)
        };
        AutomationProperties.SetName(name, Ui.Get("GroupName"));
        var dialog = Dialog(Ui.Get(group == null ? "NewGroup" : "RenameGroup"),
            name, Ui.Get(group == null ? "CreateGroup" : "OK"));
        dialog.IsPrimaryButtonEnabled = false;
        name.TextChanged += (_, _) => dialog.IsPrimaryButtonEnabled =
            !string.IsNullOrWhiteSpace(name.Text) && name.Text.Trim() != group?.Title;
        dialog.Opened += (_, _) =>
        {
            name.Focus(FocusState.Programmatic);
            name.SelectAll();
        };
        string? id = null;
        // Keep the draft selectable on a rejected rename. Retrying must
        // still use the original group's version, even after a refresh.
        dialog.PrimaryButtonClick += async (_, args) =>
        {
            var deferral = args.GetDeferral();
            name.IsReadOnly = true;
            try
            {
                var result = await core.Run(new
                {
                    op = "edit", kind = "group", id = group?.Id,
                    changes = new { title = name.Text.Trim() }, expected = group?.Heads
                });
                id = result["id"]!.ToString();
            }
            catch (Exception ex)
            {
                args.Cancel = true;
                name.Description = ex.Message;
            }
            finally
            {
                name.IsReadOnly = false;
                deferral.Complete();
            }
        };
        await dialog.ShowAsync();
        if (id == null && name.Description == null) return;
        await Reload();
        if (id == null) return;
        if (moveList != null) await MoveList(moveList, id);
        if (group == null)
        {
            Navigation.IsPaneOpen = true;
            GroupEntry(id)?.StartBringIntoView();
        }
    }

    private async Task Ungroup(Item group)
    {
        LeaveSettings();
        await SaveChanges();
        var revision = await SetDeleted("group", group.Id, true, group.Heads);
        if (revision == null) return;
        await Reload();
        Message(Ui.F("Ungrouped", group.Title), undo: () => UndoDeletion("group", group.Id, revision));
    }

    private async Task MoveList(Item list, string? groupId)
    {
        if (list.Text("group") == groupId) return;
        LeaveSettings();
        await SaveChanges();
        await core.Run(new
        {
            op = "edit", kind = "list", id = list.Id, changes = new { group = groupId }, expected = list.Heads
        });
        await Reload();
        ExpandGroup(groupId);
        ListEntries.FirstOrDefault(entry => entry.Tag as string == list.Id)?.StartBringIntoView();
    }

    private NavigationViewItem? GroupEntry(string id) => Navigation.MenuItems.OfType<NavigationViewItem>()
        .FirstOrDefault(entry => entry.Tag as string == "group:" + id);

    private void ExpandGroup(string? id)
    {
        if (id != null && GroupEntry(id) is { } entry) entry.IsExpanded = true;
    }

    private MenuFlyoutItem GroupCommand(string title, Func<Task> action, Symbol? icon = null)
    {
        var command = new MenuFlyoutItem { Text = title };
        if (icon.HasValue) command.Icon = new SymbolIcon(icon.Value);
        command.Click += async (_, _) => await Safe(action);
        return command;
    }

    private Item? draggedList;

    private NavigationViewItem CreateListEntry(string id)
    {
        var menu = new MenuFlyout();
        menu.Opening += (_, _) =>
        {
            menu.Items.Clear();
            if (lists.Find(l => l.Id == id && !l.Deleted) is not { } list) return;
            var rename = new MenuFlyoutItem { Tag = id, Text = Ui.Get("RenameList"), Icon = new SymbolIcon(Symbol.Rename) };
            rename.Click += RenameList;
            menu.Items.Add(rename);
            var move = new MenuFlyoutSubItem { Text = Ui.Get("MoveToGroup"), Icon = new SymbolIcon(Symbol.Folder) };
            foreach (var group in listGroups.Where(g => g.Id != list.Text("group")))
                move.Items.Add(GroupCommand(group.Title, () => MoveList(list, group.Id)));
            if (move.Items.Count > 0) move.Items.Add(new MenuFlyoutSeparator());
            move.Items.Add(GroupCommand(Ui.Get("NewGroup"), () => EditGroup(null, list), Symbol.Add));
            menu.Items.Add(move);
            if (list.Text("group") != null)
                menu.Items.Add(GroupCommand(Ui.Get("RemoveFromGroup"), () => MoveList(list, null), Symbol.Remove));
        };
        var entry = new NavigationViewItem { Tag = id, ContextFlyout = menu, CanDrag = true };
        entry.DragStarting += (_, e) =>
        {
            draggedList = lists.Find(l => l.Id == id && !l.Deleted);
            e.AllowedOperations = DataPackageOperation.Move;
            e.Data.SetData("Dayplify.List", id);
        };
        entry.DropCompleted += (_, _) => draggedList = null;
        return entry;
    }

    private NavigationViewItem CreateGroupEntry(string id)
    {
        var menu = new MenuFlyout();
        menu.Opening += (_, _) =>
        {
            menu.Items.Clear();
            if (listGroups.Find(g => g.Id == id) is not { } group) return;
            menu.Items.Add(GroupCommand(Ui.Get("AddListToGroup"), () => CreateList(id), Symbol.Add));
            menu.Items.Add(GroupCommand(Ui.Get("RenameGroup"), () => EditGroup(group), Symbol.Rename));
            menu.Items.Add(GroupCommand(Ui.Get("Ungroup"), () => Ungroup(group), Symbol.Remove));
        };
        var header = new NavigationViewItem
        {
            Tag = "group:" + id, SelectsOnInvoked = false,
            Icon = (PathIcon)((DataTemplate)Shell.Resources["ListGroupIcon"]).LoadContent(),
            ContextFlyout = menu, AllowDrop = true
        };
        header.DragOver += (_, e) =>
        {
            if (draggedList == null || draggedList.Text("group") == id) return;
            e.AcceptedOperation = DataPackageOperation.Move;
            e.Handled = true;
        };
        header.Drop += async (_, e) =>
        {
            if (draggedList is not { } list) return;
            e.Handled = true;
            await Safe(() => MoveList(list, id));
        };
        return header;
    }
}
