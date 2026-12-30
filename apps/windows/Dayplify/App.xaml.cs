using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Settings;

namespace Dayplify;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        // WinUI locks these settings when Application.Start runs.
        XamlOptionalChanges.EnableChange(XamlChangeId.IconNoGridOptimization);
        XamlOptionalChanges.EnableChange(XamlChangeId.DeferContextFlyoutInit);
        XamlOptionalChanges.EnableChange(XamlChangeId.OptimizeApplyStyles);
        XamlOptionalChanges.EnableChange(XamlChangeId.DefaultStyleOptimizations);
        XamlGeneratedProgram.XamlGeneratedMain();
    }
}

public partial class App : Application
{
    private MainWindow? window;
    internal static string DataRoot { get; private set; } =
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Dayplify");
    internal static bool IsAutomated { get; private set; }

    partial void ConfigureAutomation();

    public App()
    {
        ConfigureAutomation();
        InitializeComponent();
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        Ui.Initialize(Resources);
        window = new MainWindow();
        window.Activate();
    }
}
