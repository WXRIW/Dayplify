using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.System;

namespace Dayplify;

internal enum WorkspaceAction { None, AddAccount, RetryLogin, SignOut }

public sealed record WorkspaceRow(string Title, string Subtitle, string Glyph, Visibility Current)
{
    public override string ToString() => Current == Visibility.Visible
        ? string.Join(Ui.LabelSeparator, Title, Subtitle, Ui.Get("CurrentWorkspace"))
        : string.Join(Ui.LabelSeparator, Title, Subtitle);
}

public sealed partial class WorkspaceDialog : ContentDialog
{
    private readonly Core.Login? current;
    private readonly Core.Login[] saved;
    private readonly string? error;
    private readonly int waiting;

    internal WorkspaceAction Action { get; private set; }
    internal Core.Login? Selected => AccountPicker.SelectedIndex > 0 ? saved[AccountPicker.SelectedIndex - 1] : null;

    internal WorkspaceDialog(Core.Login? current, Core.Login[] saved, string status, string? error, int waiting)
    {
        this.current = current;
        this.saved = saved;
        this.error = error;
        this.waiting = waiting;
        InitializeComponent();
        SyncStatus.Text = status;
        AccountPicker.Items.Add(new WorkspaceRow(Ui.Get("LocalWorkspace"), Ui.Get("LocalOnly"), "\uE770", Visible(current == null)));
        foreach (var account in saved)
            AccountPicker.Items.Add(new WorkspaceRow(account.Username, account.Url, "\uE77B", Visible(account == current)));
        AccountPicker.SelectedIndex = Array.IndexOf(saved, current) + 1;
        AccountPicker.SelectionChanged += (_, _) => UpdateActions();
        UpdateActions();
    }

    private static Visibility Visible(bool show) => show ? Visibility.Visible : Visibility.Collapsed;

    private void UpdateActions()
    {
        var active = current != null && current == Selected;
        AccountSecurity.Visibility = Visible(active);
        SyncActions.Visibility = Visible(active);
        RetryLogin.Visibility = Visible(active && error != null);
        PrimaryButtonText = active ? Ui.Get("SyncNow") :
            AccountPicker.SelectedIndex >= 0 && Selected != current ? Ui.Get("SwitchWorkspace") : "";
        DefaultButton = PrimaryButtonText.Length > 0 ? ContentDialogButton.Primary : ContentDialogButton.None;
        var issue = active ? error ?? (waiting > 0 ? Ui.F("WaitingDetails", waiting) : null) : null;
        Error.Message = issue ?? "";
        Error.IsOpen = issue != null;
    }

    private async void OpenSecurity(object sender, RoutedEventArgs e)
    {
        if (current == null || current != Selected) return;
        bool opened;
        try { opened = current.SecurityPage() is Uri page && await Launcher.LaunchUriAsync(page); }
        catch (Exception) { opened = false; }
        if (current != Selected) return;
        if (opened) UpdateActions();
        else
        {
            Error.Message = Ui.Get("SignInSecurityError");
            Error.IsOpen = true;
            Error.StartBringIntoView();
        }
    }

    private void ChooseAction(object sender, RoutedEventArgs e)
    {
        Action = ReferenceEquals(sender, AddAccount) ? WorkspaceAction.AddAccount :
            ReferenceEquals(sender, RetryLogin) ? WorkspaceAction.RetryLogin : WorkspaceAction.SignOut;
        Hide();
    }
}
