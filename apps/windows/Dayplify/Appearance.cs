using System.Text.Json;
using Microsoft.UI.System;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.UI;

namespace Dayplify;

internal sealed record DevicePreferences(ElementTheme Theme = ElementTheme.Default, bool Reminders = true)
{
    private static string FilePath => Path.Combine(App.DataRoot, "preferences.json");

    internal static DevicePreferences Load()
    {
        if (!File.Exists(FilePath)) return new();
        var value = JsonSerializer.Deserialize<DevicePreferences>(File.ReadAllText(FilePath));
        return value != null && Enum.IsDefined(value.Theme) ? value : throw new JsonException();
    }

    internal void Save()
    {
        var temp = FilePath + "." + Guid.NewGuid().ToString("N") + ".tmp";
        try
        {
            File.WriteAllText(temp, JsonSerializer.Serialize(this));
            File.Move(temp, FilePath, true);
        }
        finally { File.Delete(temp); }
    }
}

public sealed partial class MainWindow
{
    internal DevicePreferences Preferences { get; private set; } = new();

    private void LoadPreferences()
    {
        try
        {
            Preferences = DevicePreferences.Load();
            Shell.RequestedTheme = Preferences.Theme;
        }
        catch (Exception ex) when (ex is IOException or JsonException or UnauthorizedAccessException)
        {
            Message(Ui.Get("PreferencesFallback"));
        }
    }

    internal void SavePreferences(DevicePreferences next)
    {
        next.Save();
        if (next.Theme != Preferences.Theme) Shell.RequestedTheme = next.Theme;
        Preferences = next;
    }

    private Dictionary<string, string>? colors;
    private readonly ThemeSettings themeSettings;
    private string ColorPath => Path.Combine(core.Root, "colors.json");
    private string ViewKey => query.Length > 0 ? "search" : view;
    internal string BackgroundName => colors?.GetValueOrDefault(ViewKey) ?? ViewKey switch
    {
        "star" => "violet",
        "planned" => "teal",
        "done" => "green",
        _ => "blue"
    };

    private void UpdateScene()
    {
        if (colors == null)
        {
            try
            {
                if (File.Exists(ColorPath))
                    colors = JsonSerializer.Deserialize<Dictionary<string, string>>(File.ReadAllText(ColorPath));
            }
            catch (Exception ex) when (ex is IOException or JsonException or UnauthorizedAccessException)
            {
                Message(Ui.Get("ColorFallback"));
            }
            colors ??= [];
        }
        ApplyListColor();
        SuggestButton.Visibility = ViewKey == "today" ? Visibility.Visible : Visibility.Collapsed;
    }

    internal static Color ListColor(string name, bool dark)
    {
        var color = name switch
        {
            "teal" => dark ? 0x479E98 : 0x25817C,
            "green" => dark ? 0x4AA079 : 0x2A835D,
            "violet" => dark ? 0xBC7ABC : 0x9D5D9F,
            "red" => dark ? 0xE46B67 : 0xC24F4A,
            "light_rose" => dark ? 0xF5B6C2 : 0xAC395D,
            "light_teal" => dark ? 0x8BD3CE : 0x166F6B,
            "photo_tv_tower" => dark ? 0x8795A0 : 0x546671,
            _ => dark ? 0x788CDE : 0x5C70BE
        };
        return Rgb(color);
    }

    private static Color Rgb(int rgb) => Color.FromArgb(255, (byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb);

    // Small text and star glyphs appear on both normal and selected cards.
    // Give them their own palette, independent of the large list background.
    private static Color TaskAccent(string name, bool dark) => Rgb(name switch
    {
        "teal" => dark ? 0x79DCD5 : 0x006861,
        "green" => dark ? 0x87DAA8 : 0x14693E,
        "violet" => dark ? 0xEEAFF0 : 0x834487,
        _ => dark ? 0xADC1FF : 0x3C54AA
    });

    private void ContrastChanged(ThemeSettings sender, object args) =>
        DispatcherQueue.TryEnqueue(ApplyListColor);

    private void ApplyNavigationColors()
    {
        var dark = Shell.ActualTheme == ElementTheme.Dark;
        var contrast = themeSettings.HighContrast;
        foreach (var entry in ListEntries)
        {
            if (entry.Tag is not string key || key == "trash" || entry.Icon is not { } icon ||
                icon is FontIcon font && font.FontFamily == ListChoice.EmojiFont)
                continue;
            if (contrast)
            {
                icon.ClearValue(IconElement.ForegroundProperty);
                continue;
            }

            // To Do selects the icon style by list theme, with distinct smart-list defaults.
            var theme = colors?.GetValueOrDefault(key) ?? key switch
            {
                "today" => "photo_tv_tower",
                "star" => "light_rose",
                "planned" => "light_teal",
                "all" or "done" => "red",
                _ => "blue"
            };
            var color = ListColor(theme, dark);
            if (icon.Foreground is not SolidColorBrush brush || brush.Color != color)
                icon.Foreground = new SolidColorBrush(color);
        }
    }

    private void ApplyListColor()
    {
        ApplyNavigationColors();
        var dark = Shell.ActualTheme == ElementTheme.Dark;
        Color? systemText = themeSettings.HighContrast
            ? new Windows.UI.ViewManagement.UISettings().GetColorValue(Windows.UI.ViewManagement.UIColorType.Foreground)
            : null;
        ((SolidColorBrush)Shell.Resources["ListAccent"]).Color = systemText ?? TaskAccent(BackgroundName, dark);
        ((SolidColorBrush)Shell.Resources["Overdue"]).Color = systemText ?? Rgb(dark ? 0xFF9999 : 0xC22326);
        // Blend the dark theme's #64000000 shade once. Applying opacity to
        // two separate layers leaves a visible band even on an empty list.
        static byte Shade(byte channel) => (byte)Math.Round(channel * (255 - 0x64) / 255.0);
        var color = ListColor(BackgroundName, dark);
        var surface = (SolidColorBrush)Shell.Resources["ListSurface"];
        surface.Color = dark ? Color.FromArgb(255, Shade(color.R), Shade(color.G), Shade(color.B)) : color;
        HeaderBlur.FallbackColor = surface.Color;
        FooterBlur.FallbackColor = surface.Color;
        EntryBlur.FallbackColor = surface.Color;
    }

    private void OpeningThemes(object sender, object e)
    {
        foreach (var option in ThemeMenu.Items.OfType<RadioMenuFlyoutItem>())
            option.IsChecked = KeyOf(option) == BackgroundName;
    }

    private async void SelectTheme(object sender, RoutedEventArgs e) => await Safe(() => SaveListColor(KeyOf(sender)));

    internal async Task SaveListColor(string name)
    {
        var next = new Dictionary<string, string>(colors!) { [ViewKey] = name };
        var temp = ColorPath + ".tmp";
        await File.WriteAllTextAsync(temp, JsonSerializer.Serialize(next));
        File.Move(temp, ColorPath, true);
        colors = next;
        UpdateScene();
    }

    // Use only tasks that can still be returned from the suggestions pane.
    private static bool WasInMyDay(Item item)
    {
        if (item.Done || item.Text("excluded_day") == Today) return false;
        var previous = item.Text("day");
        if (previous is { Length: 10 } && string.CompareOrdinal(previous, Today) < 0 && item.Text("excluded_day") != previous)
            return true;
        var yesterday = DateText(DateTime.Today.AddDays(-1));
        return item.Text("due") == yesterday && item.Text("excluded_day") != yesterday;
    }

    private string? emptyIllustration;

    private void UpdateEmptyState(bool isEmpty, List<Item> active)
    {
        // Only built-in views and search have an empty-state panel.
        (string? Art, string Title, string Hint)? prompt = isEmpty ? ViewKey switch
        {
            "today" when active.Any(WasInMyDay) => ("Day", Ui.Get("MyDayCatchUp"),
                Ui.Get("MyDayCatchUpHint")),
            "today" => ("Day", Ui.Get("MyDayWelcome"), Ui.Get("MyDayHint")),
            "star" => ("Important", Ui.Get("ImportantTasks"), Ui.Get("ImportantHint")),
            "planned" => ("Planned", Ui.Get("PlannedTasks"), Ui.Get("PlannedHint")),
            "all" => ("All", Ui.Get("AllTasks"), Ui.Get("AllTasksHint")),
            "done" => ("Completed", Ui.Get("CompletedTasks"), Ui.Get("CompletedHint")),
            "inbox" => ("Tasks", Ui.Get("UnsortedTasks"), Ui.Get("UnsortedHint")),
            "search" => ("Search", "", Ui.Get("NoSearchResults")),
            "trash" => (null, Ui.Get("NoRecentlyDeletedItems"), Ui.Get("RetentionHint")),
            _ => null
        } : null;
        if (prompt is not { } content)
        {
            if (Empty.Visibility == Visibility.Collapsed) return;
            Empty.Visibility = Visibility.Collapsed;
            emptyIllustration = null;
            EmptyArt.Source = null;
            EmptyTitle.Text = EmptyHint.Text = "";
            return;
        }
        (emptyIllustration, EmptyTitle.Text, EmptyHint.Text) = content;
        Empty.Style = (Style)Shell.Resources[ViewKey == "search" ? "SearchEmptyStyle" : "ListEmptyStyle"];
        Empty.Visibility = Visibility.Visible;
        UpdateEmptyArt();
        UpdateEmptyLayout();
    }

    private void UpdateEmptyArt()
    {
        if (Empty.Visibility != Visibility.Visible) return;
        if (emptyIllustration == null)
        {
            EmptyArt.Source = null;
            return;
        }

        var variant = Shell.ActualTheme == ElementTheme.Dark ? ".Dark" : "";
        var uri = new Uri($"ms-appx:///Assets/Empty/{emptyIllustration}{variant}.svg");
        if (EmptyArt.Source is not SvgImageSource source || source.UriSource != uri)
            EmptyArt.Source = new SvgImageSource(uri);
    }

    private void EmptyAreaResized(object sender, SizeChangedEventArgs e) => UpdateEmptyLayout();

    private void UpdateEmptyLayout()
    {
        if (Empty.Visibility != Visibility.Visible) return;
        // Collapse the illustration before the text when details, sorting or a
        // short window leave very little room between the header and quick add.
        bool title = EmptyTitle.Text.Length > 0;
        bool showArt = emptyIllustration != null && EmptyArea.ActualHeight >= 270 && EmptyArea.ActualWidth >= 190;
        Empty.MinWidth = Math.Clamp(EmptyArea.ActualWidth - 8, 0, 243);
        EmptyArt.Width = EmptyArt.Height = emptyIllustration == "Search" ? 150 : 128;
        EmptyArt.Visibility = showArt ? Visibility.Visible : Visibility.Collapsed;
        EmptyTitle.Visibility = title ? Visibility.Visible : Visibility.Collapsed;
        EmptyHint.Margin = title || showArt ? new Thickness(0, 8, 0, 0) : new Thickness(0);
        Empty.Padding = EmptyArea.ActualHeight < 134 ? new Thickness(8) : new Thickness(16, 16, 16, 20);
    }

    private void ShowSuggestions(object sender, object e)
    {
        var options = tasks.Where(t => IsAvailable(t) && !t.Done && !MyDay(t))
            .OrderByDescending(WasInMyDay).ThenBy(t => t.Text("due") ?? "9999")
            .ThenByDescending(t => t.Star).ThenByDescending(t => t.Created)
            .Take(20).Select(t => DescribeTask(t, false)).ToList();
        Suggestions.ItemsSource = options;
        SuggestionHint.Visibility = options.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    private async void AddSuggestion(object sender, ItemClickEventArgs e) => await Safe(async () =>
    {
        if (e.ClickedItem is TaskRow row && tasks.Find(t => t.Id == row.Id) is { } item &&
            IsAvailable(item) && !item.Done && !MyDay(item))
            await ToggleDay(item);
        ShowSuggestions(sender, e);
    });
}
