using System.Runtime.InteropServices;
using System.Text.Json;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Windows.Graphics;
using WinRT.Interop;

namespace Dayplify;

internal static class WindowPlacement
{
    private const int SW_SHOWNORMAL = 1, SW_SHOWMINIMIZED = 2, SW_SHOWMAXIMIZED = 3;
    private const int WPF_RESTORETOMAXIMIZED = 2;

    [StructLayout(LayoutKind.Sequential)]
    private struct WINDOWPLACEMENT
    {
        public int Length, Flags, ShowCmd;
        public PointInt32 MinPosition, MaxPosition;
        public int Left, Top, Right, Bottom;
    }

    [DllImport("user32.dll")]
    private static extern bool GetWindowPlacement(nint hwnd, ref WINDOWPLACEMENT placement);
    [DllImport("user32.dll")]
    private static extern bool SetWindowPlacement(nint hwnd, in WINDOWPLACEMENT placement);
    [DllImport("user32.dll")]
    private static extern uint GetDpiForWindow(nint hwnd);

    private sealed record Saved(int Left, int Top, int Right, int Bottom, bool Maximized);
    private static string FilePath => Path.Combine(App.DataRoot, "window.json");

    internal static void Initialize(Window window)
    {
        var hwnd = WindowNative.GetWindowHandle(window);
        window.Closed += (_, _) => Save(hwnd);
        if (TryRestore(hwnd)) return;

        var scale = GetDpiForWindow(hwnd) / 96.0;
        var display = DisplayArea.GetFromWindowId(window.AppWindow.Id, DisplayAreaFallback.Nearest);
        var screen = display.WorkArea;
        int width = Math.Min((int)(1180 * scale), (int)(screen.Width * 0.93));
        int height = Math.Min((int)(820 * scale), (int)(screen.Height * 0.93));
        window.AppWindow.MoveAndResize(new RectInt32(screen.X + (screen.Width - width) / 2,
            screen.Y + (screen.Height - height) / 2, width, height), display);
    }

    private static bool TryRestore(nint hwnd)
    {
        try
        {
            if (!File.Exists(FilePath)) return false;
            var saved = JsonSerializer.Deserialize<Saved>(File.ReadAllText(FilePath));
            if (saved == null || saved.Right <= saved.Left || saved.Bottom <= saved.Top) return false;

            // Keep rcNormalPosition in Win32 workspace coordinates, even when maximized.
            var placement = new WINDOWPLACEMENT
            {
                Length = Marshal.SizeOf<WINDOWPLACEMENT>(),
                ShowCmd = saved.Maximized ? SW_SHOWMAXIMIZED : SW_SHOWNORMAL,
                MaxPosition = new(-1, -1),
                Left = saved.Left, Top = saved.Top, Right = saved.Right, Bottom = saved.Bottom
            };
            return SetWindowPlacement(hwnd, in placement);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or JsonException)
        {
            return false;
        }
    }

    private static void Save(nint hwnd)
    {
        var placement = new WINDOWPLACEMENT { Length = Marshal.SizeOf<WINDOWPLACEMENT>() };
        if (!GetWindowPlacement(hwnd, ref placement)) return;
        bool maximized = placement.ShowCmd == SW_SHOWMAXIMIZED ||
            (placement.ShowCmd == SW_SHOWMINIMIZED && (placement.Flags & WPF_RESTORETOMAXIMIZED) != 0);
        var saved = new Saved(placement.Left, placement.Top, placement.Right, placement.Bottom, maximized);
        try
        {
            File.WriteAllText(FilePath, JsonSerializer.Serialize(saved));
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            // Window preferences must never block closing the app.
        }
    }
}
