using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Dayplify;

public sealed partial class LoginDialog : ContentDialog
{
    private readonly MainWindow owner;
    private bool registering, busy;

    internal LoginDialog(MainWindow owner, string? url, string? username)
    {
        this.owner = owner;
        InitializeComponent();
        if (username != null) Title = Ui.Get("SignInAgain");
        AccountServer.Text = url ?? "http://127.0.0.1:45821";
        AccountUser.Text = username ?? "";
        AccountServer.TextChanged += (_, _) => Validate();
        AccountUser.TextChanged += (_, _) => Validate();
        AccountPassword.PasswordChanged += (_, _) => Validate();
        ConfirmPassword.PasswordChanged += (_, _) => Validate();
        AccountMode.SelectedItem = SignInMode;
        AccountMode.SelectionChanged += (_, _) => UpdateMode();
        UpdateMode();
        Opened += (_, _) =>
        {
            Control first = username != null ? AccountPassword : AccountServer;
            first.Focus(FocusState.Programmatic);
        };
    }

    private void UpdateMode()
    {
        registering = AccountMode.SelectedItem == RegisterMode;
        ClearPasswords();
        ConfirmPassword.Visibility = registering ? Visibility.Visible : Visibility.Collapsed;
        LoginHint.Text = Ui.Get(registering ? "RegistrationHint" : "SignInHint");
        PrimaryButtonText = Ui.Get(registering ? "Register" : "SignIn");
        Error.IsOpen = false;
        Validate();
    }

    private void Validate()
    {
        IsPrimaryButtonEnabled = !busy &&
            !string.IsNullOrWhiteSpace(AccountServer.Text) && !string.IsNullOrWhiteSpace(AccountUser.Text) &&
            AccountPassword.Password.Length > 0 && (!registering || ConfirmPassword.Password.Length > 0);
    }

    private void SetBusy(bool value)
    {
        busy = value;
        foreach (var field in Fields.Children.OfType<Control>()) field.IsEnabled = !busy;
        Working.Visibility = busy ? Visibility.Visible : Visibility.Collapsed;
        Validate();
    }

    private async void Submit(ContentDialog sender, ContentDialogButtonClickEventArgs args)
    {
        var deferral = args.GetDeferral();
        SetBusy(true);
        Error.IsOpen = false;
        try
        {
            if (registering && AccountPassword.Password != ConfirmPassword.Password)
                throw new InvalidOperationException(Ui.Get("PasswordMismatch"));
            await owner.AuthenticateWorkspace(registering, AccountServer.Text.Trim(), AccountUser.Text.Trim(),
                AccountPassword.Password);
        }
        catch (Exception ex)
        {
            args.Cancel = true;
            Error.Message = ex.Message;
            Error.IsOpen = true;
            Error.StartBringIntoView();
        }
        finally
        {
            SetBusy(false);
            deferral.Complete();
        }
    }

    private void ClearPasswords() => AccountPassword.Password = ConfirmPassword.Password = "";
    private void OnClosed(ContentDialog sender, ContentDialogClosedEventArgs args) => ClearPasswords();
    private void OnClosing(ContentDialog sender, ContentDialogClosingEventArgs args) => args.Cancel = busy;
}
