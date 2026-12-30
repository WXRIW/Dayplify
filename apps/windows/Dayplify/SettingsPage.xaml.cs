using System.Reflection;
using System.Runtime.InteropServices;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.ApplicationModel.DataTransfer;
using Windows.System;

namespace Dayplify;

public sealed record ColorChoice(string Id, string Label, SolidColorBrush Brush)
{
    public override string ToString() => Label;
}

public sealed partial class SettingsPage : Page
{
    private readonly MainWindow owner;
    internal bool IsBusy { get; private set; }
    internal string VersionInfo { get; }
    private int copyAttempt;

    internal SettingsPage(MainWindow owner, Core.Login? login, string status)
    {
        this.owner = owner;
        InitializeComponent();
        SizeChanged += (_, e) =>
        {
            // Keep the scroll viewport full width, even when the form is narrower.
            var inset = Math.Max(36, (e.NewSize.Width - 1000) / 2);
            Body.Padding = e.NewSize.Width < 520
                ? new Thickness(16, 16, 16, 8) : new Thickness(inset, 16, inset, 0);
        };
        var assembly = typeof(App).Assembly;
        var version = assembly.GetCustomAttribute<AssemblyInformationalVersionAttribute>()?.InformationalVersion.Split('+')[0]
            ?? assembly.GetName().Version!.ToString(3);
        var platform = RuntimeInformation.ProcessArchitecture == Architecture.Arm64 ? "Windows ARM64" : "Windows x64";
        VersionLabel.Text = $"{Ui.F("AppVersion", version)} · {platform}";
        VersionInfo = $"Dayplify {version} · {platform}";
        AutomationProperties.SetHelpText(CopyVersionButton, VersionLabel.Text);
        ProfileName.Text = login?.Username ?? Ui.Get("LocalWorkspace");
        ToolTipService.SetToolTip(ProfileName, login?.Username);
        ImportOptions.Header = Ui.F("GraphDestination", login?.ToString() ?? ProfileName.Text);
        UpdateStatus(status);
        SetupPreferences();
    }

    internal void UpdateStatus(string status)
    {
        ProfileStatus.Text = status;
        AutomationProperties.SetName(ManageAccounts, string.Join(Ui.LabelSeparator, Ui.Get("ManageAccountTip"), ProfileName.Text));
        AutomationProperties.SetHelpText(ManageAccounts, status);
    }

    private async void ShowAccounts(object sender, RoutedEventArgs e) => await owner.ManageAccounts();

    private async void CopyVersion(object sender, RoutedEventArgs e)
    {
        var attempt = ++copyAttempt;
        bool copied;
        try
        {
            var data = new DataPackage();
            data.SetText(VersionInfo);
            copied = Clipboard.SetContentWithOptions(data, new ClipboardContentOptions());
            if (copied) Clipboard.Flush();
        }
        catch (Exception) { copied = false; }

        var message = Ui.Get(copied ? "VersionCopied" : "CopyVersionFailed");
        CopyIcon.Symbol = copied ? Symbol.Accept : Symbol.Copy;
        ToolTipService.SetToolTip(CopyVersionButton, message);
        FrameworkElementAutomationPeer.FromElement(CopyVersionButton)?.RaiseNotificationEvent(
            copied ? AutomationNotificationKind.ActionCompleted : AutomationNotificationKind.ActionAborted,
            AutomationNotificationProcessing.MostRecent, message, "CopyVersion");
        if (!copied) ShowError(message);
        else if (Error.Message == Ui.Get("CopyVersionFailed")) Error.IsOpen = false;
        await Task.Delay(2000);
        if (attempt != copyAttempt) return;
        CopyIcon.Symbol = Symbol.Copy;
        ToolTipService.SetToolTip(CopyVersionButton, Ui.Get("CopyVersion"));
    }

    private void PageKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key != VirtualKey.Escape || ThemeOptions.IsDropDownOpen || ColorOptions.IsDropDownOpen) return;
        e.Handled = true;
        owner.BackFromSettings();
    }

    private async void Import(XamlUICommand sender, ExecuteRequestedEventArgs e)
    {
        if (IsBusy) return;
        SetBusy(true);
        Error.IsOpen = false;
        ImportStatus.IsOpen = false;
        try
        {
            if (e.Parameter is "File") await owner.ImportTodoFile();
            else if (e.Parameter is "Microsoft") await owner.ImportTodoOnline();
        }
        catch (Exception ex) { ShowError(ex.Message); }
        finally { SetBusy(false); }
    }

    private void SetBusy(bool value)
    {
        IsBusy = value;
        owner.SetSettingsBusy(value);
        ManageAccounts.IsEnabled = OnlineImport.IsEnabled = FileImport.IsEnabled = ColorOptions.IsEnabled = !value;
    }

    internal void ShowImportNotice(string message, bool error)
    {
        ImportStatus.Severity = error ? InfoBarSeverity.Error : InfoBarSeverity.Informational;
        ImportStatus.Message = message;
        ImportStatus.IsOpen = true;
        DispatcherQueue.TryEnqueue(() => ImportStatus.StartBringIntoView());
    }

    internal void ShowError(string message)
    {
        Error.Message = message;
        Error.IsOpen = true;
        Error.StartBringIntoView();
    }

    private void SetupPreferences()
    {
        ThemeOptions.SelectedIndex = (int)owner.Preferences.Theme;
        Reminders.IsOn = owner.Preferences.Reminders;
        ThemeOptions.SelectionChanged += (_, _) =>
        {
            if (ThemeOptions.SelectedIndex >= 0)
                SavePreferences(owner.Preferences with { Theme = (ElementTheme)ThemeOptions.SelectedIndex });
        };
        Reminders.Toggled += (_, _) => SavePreferences(owner.Preferences with { Reminders = Reminders.IsOn });

        foreach (var (id, label) in new[] { ("teal", "Teal"), ("blue", "Indigo"), ("green", "Green"), ("violet", "Violet") })
            ColorOptions.Items.Add(new ColorChoice(id, Ui.Get(label), new SolidColorBrush(MainWindow.ListColor(id, ActualTheme == ElementTheme.Dark))));
        ColorOptions.SelectedItem = SavedColor;
        ColorOptions.SelectionChanged += ColorChanged;
        ActualThemeChanged += (_, _) =>
        {
            foreach (ColorChoice choice in ColorOptions.Items)
                choice.Brush.Color = MainWindow.ListColor(choice.Id, ActualTheme == ElementTheme.Dark);
        };
    }

    private ColorChoice? SavedColor => ColorOptions.Items.OfType<ColorChoice>().FirstOrDefault(item => item.Id == owner.BackgroundName);

    private async void ColorChanged(object sender, SelectionChangedEventArgs e)
    {
        if (IsBusy || ColorOptions.SelectedItem is not ColorChoice choice || choice.Id == owner.BackgroundName) return;
        SetBusy(true);
        Error.IsOpen = false;
        try { await owner.SaveListColor(choice.Id); }
        catch (Exception ex)
        {
            ColorOptions.SelectedItem = SavedColor;
            ShowError(ex.Message);
        }
        finally { SetBusy(false); }
    }

    private void SavePreferences(DevicePreferences next)
    {
        if (next == owner.Preferences) return;
        Error.IsOpen = false;
        try { owner.SavePreferences(next); }
        catch (Exception ex)
        {
            ThemeOptions.SelectedIndex = (int)owner.Preferences.Theme;
            Reminders.IsOn = owner.Preferences.Reminders;
            ShowError(ex.Message);
        }
    }
}
