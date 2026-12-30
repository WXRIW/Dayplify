using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using System.Text.Json.Nodes;

namespace Dayplify;

public sealed partial class MainWindow
{
    private bool managingAccounts;
    private SettingsPage? CurrentSettings => SettingsHost.Content as SettingsPage;

    private async void Settings(object sender, RoutedEventArgs e) => await Safe(OpenSettings);
    private async void AccountClicked(object sender, RoutedEventArgs e) => await ManageAccounts();
    internal Task ManageAccounts() => Safe(OpenAccounts);

    internal void SetSettingsBusy(bool busy)
    {
        AppTitle.IsBackButtonEnabled = Search.IsEnabled = AccountButton.IsEnabled = !busy;
    }

    private async Task OpenSettings()
    {
        if (Navigation.DisplayMode != NavigationViewDisplayMode.Expanded)
            Navigation.IsPaneOpen = false;
        if (CurrentSettings != null) return;
        try
        {
            await SaveChanges();
            // Keep the list tree alive, including the current draft, scroll position and details pane.
            SettingsHost.Content = new SettingsPage(this, login, Status.Text);
            Split.Visibility = Visibility.Collapsed;
            SettingsHost.Visibility = Visibility.Visible;
            AppTitle.IsBackButtonVisible = true;
        }
        finally { SelectNavigation(); }
    }

    private void LeaveSettings()
    {
        if (CurrentSettings == null) return;
        SettingsHost.Visibility = Visibility.Collapsed;
        SettingsHost.Content = null;
        AppTitle.IsBackButtonVisible = false;
        Split.Visibility = Visibility.Visible;
        SelectNavigation();
    }

    internal void BackFromSettings()
    {
        if (managingAccounts || CurrentSettings is not { IsBusy: false }) return;
        LeaveSettings();
        if (Navigation.IsPaneOpen && Navigation.SelectedItem is Control selected)
            selected.Focus(FocusState.Programmatic);
        else if (Rows.Items.Count > 0)
            Rows.Focus(FocusState.Programmatic);
        else if (QuickEntry.Visibility == Visibility.Visible)
            Entry.Focus(FocusState.Programmatic);
    }

    private async Task OpenAccounts()
    {
        if (Navigation.DisplayMode != NavigationViewDisplayMode.Expanded)
            Navigation.IsPaneOpen = false;
        await SaveChanges();
        if (syncing || activeActions > 1)
        {
            if (CurrentSettings is { } page) page.ShowError(Ui.Get("WaitForAction"));
            else Message(Ui.Get("WaitForAction"));
            return;
        }

        managingAccounts = true;
        try
        {
            var saved = accounts.Load().Logins;
            RefreshSession(saved);
            if (!await ChooseWorkspace(saved)) return;
        }
        finally { managingAccounts = false; }

        LeaveSettings();
        await Sync(true);
    }

    // Show only one native dialog at a time. Canceling a nested action returns
    // to the account chooser. Canceling a direct sign-in leaves the caller intact.
    private async Task<bool> ChooseWorkspace(Core.Login[] saved)
    {
        if (login == null && saved.Length == 0)
            return await SignIn(null, null);

        while (true)
        {
            var chooser = new WorkspaceDialog(login, saved, Status.Text, syncError, waiting)
            {
                XamlRoot = Shell.XamlRoot, RequestedTheme = Shell.ActualTheme
            };
            if (await chooser.ShowAsync() == ContentDialogResult.Primary)
            {
                if (chooser.Selected != login) await SwitchWorkspace(chooser.Selected);
                return true;
            }

            switch (chooser.Action)
            {
                case WorkspaceAction.AddAccount:
                case WorkspaceAction.RetryLogin:
                    var server = chooser.Selected?.Url ?? login?.Url ?? saved.FirstOrDefault()?.Url;
                    var user = chooser.Action == WorkspaceAction.RetryLogin ? login?.Username : null;
                    if (await SignIn(server, user)) return true;
                    break;
                case WorkspaceAction.SignOut when login != null:
                    var confirm = Dialog(Ui.F("SignOutPrompt", login.Username), Ui.F("SignOutHint", pending), Ui.Get("SignOut"));
                    confirm.DefaultButton = ContentDialogButton.Close;
                    if (await confirm.ShowAsync() != ContentDialogResult.Primary) break;
                    await SwitchWorkspace(null, signOut: true);
                    return true;
                default:
                    return false;
            }
        }
    }

    private async Task<bool> SignIn(string? url, string? username)
    {
        var dialog = new LoginDialog(this, url, username)
        {
            XamlRoot = Shell.XamlRoot, RequestedTheme = Shell.ActualTheme
        };
        return await dialog.ShowAsync() == ContentDialogResult.Primary;
    }

    internal async Task AuthenticateWorkspace(bool register, string url, string username, string password)
    {
        var next = await accounts.Authenticate(register, url, username, password);
        await SwitchWorkspace(next, authenticated: true);
    }

    private async Task RevokeSession(Core.Login previous)
    {
        try { await accounts.Open(previous).Logout(previous); }
        catch
        {
            Message(Ui.Get("RevokeFailed"), true);
        }
    }

    internal async Task SwitchWorkspace(Core.Login? next, bool authenticated = false, bool signOut = false)
    {
        var revoke = signOut ? login : null;
        Core destination;
        JsonNode snapshot;
        try
        {
            (destination, snapshot) = await accounts.LoadWorkspace(next);
            revoke = accounts.Select(next, authenticated, revoke) ?? revoke;
        }
        catch when (authenticated && next != null)
        {
            // No saved credentials can use this new session. After Select
            // commits it belongs to the profile even if rendering later fails.
            await RevokeSession(next);
            throw;
        }
        if (revoke != null) _ = RevokeSession(revoke);
        if (next != null && login?.Profile == next.Profile)
        {
            // Re-authenticating after session expiry or a server restore does
            // not change workspaces. Preserve drafts and the current view.
            core = destination;
            login = next;
            syncError = null;
            pendingDetailRefresh = selection;
            LoadSnapshot(snapshot);
            return;
        }
        ClearSelection();
        dismiss.Stop();
        Notice.IsOpen = false;
        Notice.ActionButton = null;
        Notice.Message = "";
        reminded.Clear();
        nameEdit = null;
        draggedList = null;
        composingBox = null;
        view = "today";
        query = Search.Text = "";
        FindChild<TextBox>(Search)?.ClearUndoRedoHistory();
        foreach (var editor in new[] { Entry, EditTitle, EditNotes, StepInput, ListTitleEditor })
        {
            editor.Text = "";
            editor.ClearUndoRedoHistory();
        }
        Created.Text = "";
        Steps.ItemsSource = FileList.ItemsSource = History.ItemsSource = EditList.ItemsSource = Suggestions.ItemsSource = null;
        editDue = editAlarm = null;
        ResetQuickSchedule();
        colors = null;
        completedHidden = false;
        lastSync = null;
        syncError = null;
        showingSyncIssue = false;
        core = destination;
        login = next;
        LoadSnapshot(snapshot);
    }

    private string? pendingDetailRefresh;
    private Core.Revision? displayedRevision;

    private Core.Login? RefreshSession(Core.Login[] saved)
    {
        if (login is not { } active) return null;
        // Another process may have renewed this session, selected an
        // unrelated workspace, or signed out. Never adopt its selection.
        var current = saved.FirstOrDefault(s => s.Profile == active.Profile && s.Url == active.Url);
        if (current != null && current != active)
        {
            login = current;
            lastSync = null;
            syncError = null;
            UpdateStatus();
        }
        return current;
    }

    private async Task<Core.Login?> SavedSession() =>
        login == null ? null : RefreshSession((await Task.Run(accounts.Load)).Logins);

    private async Task Sync(bool manual)
    {
        // An open detail pane may stay visible indefinitely on a wide window.
        // Only defer the automatic poll for an actual edit or IME composition.
        bool Editing() => HasPendingEdits || composingBox != null;
        if (syncing || login == null || (!manual && Editing()))
            return;
        syncing = true;
        // A quiet background poll shouldn't flash "Syncing" every 20 seconds.
        if (manual || (lastSync == null && syncError == null)) UpdateStatus();
        try
        {
            var previous = login;
            var session = await SavedSession() ?? throw new InvalidDataException(Ui.Get("InvalidProfile"));
            var result = await core.Sync(session);
            bool restored = result["restored"]!.GetValue<bool>();
            // Windows sharing a database also share its cursor. Even when
            // nothing crossed the network, a sibling may have uploaded edits.
            var revision = await Task.Run(core.ReadRevision);
            if (manual || session != previous || syncError != null || restored || revision == null ||
                revision != displayedRevision || result["sent"]!.GetValue<int>() > 0 || result["received"]!.GetValue<int>() > 0)
            {
                await Reload();
                // Only use a sequence captured *before* the snapshot. A write
                // racing this read can cause one extra refresh, never mask one.
                if (revision?.Pending == pending && revision.Waiting == waiting)
                    displayedRevision = revision;
                pendingDetailRefresh = selection;
            }
            // Typing can start while the request is in flight. Retry on the
            // next idle poll even when the server has no further changes.
            if (selection is string id && pendingDetailRefresh == id && !Editing())
            {
                if (tasks.Find(t => t.Id == id && IsAvailable(t)) is Item item)
                    await OpenDetails(item);
                else if (StepInput.Text.Length == 0)
                    ClearSelection();
            }
            lastSync = DateTimeOffset.Now;
            syncError = null;
            if (showingSyncIssue && waiting == 0) Notice.IsOpen = false;
            if ((manual || restored) && waiting > 0)
                Message(Ui.F("WaitingChanges", waiting), error: true, syncIssue: true);
            else if (restored && !Notice.IsOpen)
                Message(Ui.Get("ServerRestored"));
        }
        catch (Exception ex)
        {
            syncError = Ui.F("SyncFailure", ex.Message);
            if (manual) Message(Ui.Get("SyncRetry"), error: true, syncIssue: true);
        }
        finally { syncing = false; UpdateStatus(); }
    }

    private readonly HashSet<string> reminded = [];
    private Task CheckReminders()
    {
        // The window has a single InfoBar. Leave other due tasks pending until it closes.
        if (!Preferences.Reminders || Notice.IsOpen || CurrentSettings != null) return Task.CompletedTask;
        var now = DateTimeOffset.Now;
        foreach (var t in tasks.Where(t => IsAvailable(t) && !t.Done))
        {
            var date = Parsed(t.Text("remind"));
            if (date is { } dt && dt <= now && dt > now.AddDays(-1) && reminded.Add(t.Id + ":" + dt.ToUnixTimeSeconds()))
            {
                Message(Ui.F("ReminderTitle", t.Title));
                break;
            }
        }
        return Task.CompletedTask;
    }

}
