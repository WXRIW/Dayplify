using System.Collections;
using System.Globalization;
using System.Resources;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;

namespace Dayplify;

internal static class Ui
{
    private static readonly ResourceManager Catalog = new("Dayplify.Strings", typeof(Ui).Assembly);
    internal static bool Chinese { get; private set; }
    internal static string Language => Chinese ? "zh-Hans" : "en";
    internal static string MenuFont => Chinese ? "Microsoft YaHei UI" : "Segoe UI Variable Text";
    private static CultureInfo Format => CultureInfo.CurrentCulture;
    internal static bool TwelveHour => Format.DateTimeFormat.ShortTimePattern.Contains('t');

    internal static void Initialize(ResourceDictionary resources)
    {
        var args = Environment.GetCommandLineArgs();
        int index = Array.IndexOf(args, "--language");
        string? requested = index >= 0 && index + 1 < args.Length
            ? args[index + 1] : Environment.GetEnvironmentVariable("DAYPLIFY_LANG");
        var system = CultureInfo.CurrentUICulture;
        Chinese = (string.IsNullOrEmpty(requested) ? system.Name : requested)
            .StartsWith("zh", StringComparison.OrdinalIgnoreCase);
        var locale = Chinese ? "zh-CN" : "en-US";
        if (!string.IsNullOrWhiteSpace(requested) && requested.StartsWith("en-", StringComparison.OrdinalIgnoreCase))
        {
            try { locale = CultureInfo.GetCultureInfo(requested).Name; }
            catch (CultureNotFoundException) { }
        }
        else if (string.IsNullOrEmpty(requested) && system.TwoLetterISOLanguageName == "en")
            locale = system.Name;
        var ui = CultureInfo.GetCultureInfo(locale);
        CultureInfo.DefaultThreadCurrentUICulture = ui;
        CultureInfo.CurrentUICulture = ui;
        if (Format.TwoLetterISOLanguageName != ui.TwoLetterISOLanguageName || !string.IsNullOrEmpty(requested))
        {
            CultureInfo.DefaultThreadCurrentCulture = ui;
            CultureInfo.CurrentCulture = ui;
        }

        // Only add application labels. Values bound to user data stay verbatim.
        resources["UiLanguage"] = ui.Name;
        resources["UiMenuFont"] = new FontFamily(MenuFont);
        foreach (DictionaryEntry entry in Catalog.GetResourceSet(ui, true, true)!)
            resources["Ui" + entry.Key] = (string)entry.Value!;
    }

    internal static string Get(string key) => Catalog.GetString(key)
        ?? throw new MissingManifestResourceException(key);
    internal static string F(string key, params object?[] args) => string.Format(Format, Get(key), args);
    internal static string Count(string key, int count) => F(key + (count == 1 ? "One" : "Other"), count);
    internal static string LabelSeparator => Chinese ? "，" : ", ";
    internal static string Time(DateTimeOffset time) => time.ToString("t", Format);
    internal static string Date(DateTimeOffset date, bool year = false)
    {
        if (Chinese) return date.ToString(year ? "yyyy年M月d日" : "M月d日", Format);
        var dayFirst = Format.DateTimeFormat.MonthDayPattern.StartsWith('d');
        return date.ToString(dayFirst ? (year ? "d MMM yyyy" : "d MMM")
            : (year ? "MMM d, yyyy" : "MMM d"), Format);
    }

    internal static string DetailDate(DateTimeOffset date)
    {
        var label = Date(date, date.Year != DateTime.Today.Year);
        var weekday = date.ToString("ddd", Format);
        return Chinese ? $"{label} {weekday}" : $"{weekday}, {label}";
    }

    internal static string TodayLabel => DateTime.Today.ToString(Chinese ? "M月d日  dddd" :
        Format.DateTimeFormat.MonthDayPattern.StartsWith('d') ? "dddd, d MMMM" : "dddd, MMMM d", Format);
}
