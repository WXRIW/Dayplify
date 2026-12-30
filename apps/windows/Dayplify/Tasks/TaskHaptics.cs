using Windows.Devices.Haptics;
using Windows.Foundation.Metadata;

namespace Dayplify;

internal static class TaskHaptics
{
    private static readonly bool Available = ApiInformation.IsTypePresent("Windows.Devices.Haptics.InputHapticsManager");

    // Called on the UI thread. Let Windows route feedback to the current input device.
    internal static void Pulse()
    {
        if (App.IsAutomated || !OperatingSystem.IsWindowsVersionAtLeast(10, 0, 26100) || !Available) return;
        try
        {
            if (InputHapticsManager.IsSupported())
                InputHapticsManager.GetForCurrentThread()?.TrySendHapticWaveform(
                    KnownSimpleHapticsControllerWaveforms.Click, 0);
        }
        catch (Exception ex) when (ex is System.Runtime.InteropServices.COMException or InvalidOperationException or NotSupportedException)
        {
            // A disconnected device must not turn a successful edit into a failed one.
        }
    }
}
