using System.Collections.ObjectModel;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.UI.Text;

namespace Dayplify;

// Plain data for the stock WinUI list and ItemsControl templates.
public sealed partial class TaskGroup(string title, IEnumerable<TaskRow> rows, int? completedCount = null, bool closed = false) : ObservableCollection<TaskRow>(rows)
{
    public string Title { get; } = title;
    public Visibility Visible => Title.Length == 0 ? Visibility.Collapsed : Visibility.Visible;
    public bool Toggle => completedCount.HasValue;
    public Visibility ShowToggle => Toggle ? Visibility.Visible : Visibility.Collapsed;
    public string CountText => completedCount?.ToString() ?? "";
    public string AccessibleTitle => Toggle ? Ui.F("CompletedCount", CountText) : Title;
    public string? ToggleTip => Toggle
        ? Ui.F((closed ? "ExpandGroup" : "CollapseGroup") + (completedCount == 1 ? "One" : "Other"), Title, CountText)
        : null;
    public string Glyph => closed ? "\uE76C" : "\uE70D";
}

internal readonly record struct TaskHint(string Label, string? Glyph = null, string? ShortLabel = null, DateTime? Due = null);

public sealed partial record ListChoice(string Id, string Title, string Label, string? Emoji)
{
    internal static FontFamily EmojiFont { get; } = new("Segoe UI Emoji");
    internal static FontFamily SymbolFont => (FontFamily)Application.Current.Resources["SymbolThemeFontFamily"];
    public string Glyph => Emoji ?? "\uE8FD";
    public FontFamily GlyphFont => Emoji == null ? SymbolFont : EmojiFont;
    public override string ToString() => Title;
}

public sealed partial class TaskRow
{
    public required string Id { get; init; }
    public required string Title { get; init; }
    internal IReadOnlyList<TaskHint> Hints { get; init; } = [];
    public string Description => string.Join(Ui.LabelSeparator, Hints.Select(h => h.Label));
    public bool Done { get; init; }
    public bool Starred { get; init; }
    public bool InMyDay { get; init; }
    public bool Deleted { get; init; }
    public bool IsList { get; init; }
    public Visibility Active => Deleted ? Visibility.Collapsed : Visibility.Visible;
    public Visibility InTrash => Deleted ? Visibility.Visible : Visibility.Collapsed;
    public Visibility HasDescription => Hints.Count == 0 ? Visibility.Collapsed : Visibility.Visible;
    internal static string StarLabel(bool starred) => starred ? Ui.Get("RemoveFromImportant") : Ui.Get("MarkAsImportant");
    internal static string CompletionLabel(bool done) => done ? Ui.Get("MarkAsIncomplete") : Ui.Get("MarkAsCompleted");
    internal static string CompletionHint(bool done) => Ui.Get(done ? "MarkAsIncomplete" : "CompleteTaskTip");
    public string CompletionTip => CompletionHint(Done);
    public string? OpenTip => Deleted ? null : Ui.Get("OpenTaskTip");
    public string StarAction => StarLabel(Starred);
    public string DayAction => InMyDay ? Ui.Get("RemoveFromMyDay") : Ui.Get("AddToMyDay");
    public string? ListEmoji { get; init; }
    public string DeletedGlyph => ListEmoji ?? (IsList ? "\uE8FD" : "\uE823");
    public FontFamily DeletedFont => ListEmoji == null ? ListChoice.SymbolFont : ListChoice.EmojiFont;
    public TextDecorations Decoration => Done ? TextDecorations.Strikethrough : TextDecorations.None;
    public double TitleOpacity => Done ? 0.65 : 1;
}

// Each hint owns its leading separator so trimming never leaves a trailing dot.
// The final child is the overflow indicator.
public sealed partial class TaskHintPanel : Panel
{
    private int visibleCount;
    private bool showEllipsis;
    internal Grid? DueHint { get; set; }

    // Reserve the full separator and icon, then a character and an ellipsis.
    private static bool CanTrim(Grid group, double width, double ellipsis) =>
        group.Children[^1] is TextBlock label &&
        width >= group.DesiredSize.Width - label.DesiredSize.Width + 2 * ellipsis;

    protected override Size MeasureOverride(Size availableSize)
    {
        if (Children.Count == 0) return default;
        var natural = new Size(double.PositiveInfinity, availableSize.Height);
        double width = 0, height = 0;
        visibleCount = Children.Count - 1;
        var ellipsis = Children[visibleCount];
        ellipsis.Measure(natural);
        for (int i = 0; i < visibleCount; i++)
        {
            var child = Children[i];
            child.Measure(natural);
            width += child.DesiredSize.Width;
            height = Math.Max(height, child.DesiredSize.Height);
            if (child == DueHint && Children[0] is Grid list && list.Children[0] is TextBlock)
            {
                // A long list name should not push a due date out of view.
                // Keep at least a character and ellipsis, plus a cue for later hints.
                double original = list.DesiredSize.Width;
                double tail = i + 1 < visibleCount ? ellipsis.DesiredSize.Width : 0;
                double room = Math.Floor(availableSize.Width - (width - original) - tail);
                if (room < original && CanTrim(list, room, ellipsis.DesiredSize.Width))
                {
                    list.Measure(new Size(room, availableSize.Height));
                    width -= original - list.DesiredSize.Width;
                }
            }
        }
        showEllipsis = width > availableSize.Width;
        if (showEllipsis)
        {
            // An icon and its label must never be clipped independently.
            double remaining = availableSize.Width;
            for (int i = 0; i < visibleCount; i++)
            {
                var child = Children[i];
                if (child.DesiredSize.Width + ellipsis.DesiredSize.Width <= remaining)
                {
                    remaining -= child.DesiredSize.Width;
                    continue;
                }
                visibleCount = i;
                // If the whole hint fits but the overflow cue doesn't, trim
                // the label itself to make the hidden content apparent.
                double limit = child.DesiredSize.Width > remaining ? remaining : remaining - ellipsis.DesiredSize.Width;
                if (child is Grid group && CanTrim(group, limit, ellipsis.DesiredSize.Width))
                {
                    child.Measure(new Size(limit, availableSize.Height));
                    visibleCount++;
                    showEllipsis = false;
                }
                break;
            }
        }
        return new Size(Math.Min(width, availableSize.Width), height);
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        double x = 0;
        for (int i = 0; i < Children.Count; i++)
        {
            var child = Children[i];
            bool visible = i < visibleCount || (showEllipsis && i == Children.Count - 1);
            double width = visible ? child.DesiredSize.Width : 0;
            child.Arrange(visible ? new Rect(x, 0, width, finalSize.Height) : default);
            x += width;
        }
        return finalSize;
    }
}

public sealed partial class MainWindow
{
    private const string TaskHintSeparator = "∙";

    private void TaskHintsChanged(FrameworkElement sender, DataContextChangedEventArgs args)
    {
        var panel = (TaskHintPanel)sender;
        panel.DueHint = null;
        var parts = panel.Children;
        parts.Clear();
        if (args.NewValue is not TaskRow { Hints.Count: > 0 } task)
            return;
        foreach (var hint in task.Hints)
        {
            var group = new Grid();
            void AddPart(FrameworkElement part, GridLength width)
            {
                Grid.SetColumn(part, group.ColumnDefinitions.Count);
                group.ColumnDefinitions.Add(new ColumnDefinition { Width = width });
                group.Children.Add(part);
            }
            if (parts.Count > 0)
            {
                var separator = new TextBlock
                {
                    Text = TaskHintSeparator, Margin = new Thickness(6, 0, 6, 0),
                    FontWeight = Microsoft.UI.Text.FontWeights.ExtraBold
                };
                AutomationProperties.SetAccessibilityView(separator, AccessibilityView.Raw);
                AddPart(separator, GridLength.Auto);
            }
            var label = hint.ShortLabel ?? hint.Label;
            Brush? brush = null;
            if (!task.Done && hint.Due is { } due && due <= DateTime.Today)
                brush = (Brush)Shell.Resources[due < DateTime.Today ? "Overdue" : "ListAccent"];
            if (hint.Glyph != null)
            {
                // The symbol font sits slightly above tight caption text.
                var icon = new FontIcon { Glyph = hint.Glyph, Margin = new Thickness(0, 1, label.Length > 0 ? 3 : 0, 0) };
                if (brush != null)
                    icon.Foreground = brush;
                AddPart(icon, GridLength.Auto);
            }
            if (label.Length > 0)
            {
                var text = new TextBlock { Text = label, TextTrimming = TextTrimming.CharacterEllipsis };
                if (brush != null)
                    text.Foreground = brush;
                AddPart(text, new GridLength(1, GridUnitType.Star));
            }
            if (hint.Due.HasValue)
                panel.DueHint = group;
            parts.Add(group);
        }
        parts.Add(new TextBlock { Text = "…" });
    }
}

public sealed partial record StepRow(string Key, string Title, bool Done)
{
    public required string Revision { get; set; }
    public string CompletionTip => Ui.Get(Done ? "UncompleteStepTip" : "CompleteStepTip");
}
public sealed partial record FileRow(string Key, string Title, long Size, string? LocalPath)
{
    public string Action => Ui.Get(LocalPath == null ? "DownloadAndSave" : "SaveAs");
    public string FallbackGlyph => LocalPath == null ? "\uE896" : "\uE8A5";
    private string Extension => Path.GetExtension(Title).TrimStart('.').ToUpperInvariant();
    internal bool IsPicture => Extension is "PNG" or "JPG" or "JPEG" or "JFIF" or "BMP" or "GIF"
        or "WEBP" or "TIF" or "TIFF" or "HEIC" or "HEIF" or "AVIF" or "ICO";

    public string Metadata
    {
        get
        {
            var size = Size switch
            {
                >= 1024 * 1024 => $"{Size / 1048576d:0.#} MB",
                >= 1024 => $"{Size / 1024d:0.#} KB",
                _ => $"{Size} B"
            };
            var type = IsPicture ? Ui.Get("AttachmentImage") : Extension;
            return type.Length == 0 ? size : $"{size} · {type}";
        }
    }
}
public sealed partial record HistoryRow(string Field, string Value)
{
    public string Title => Field == "notes" ? Ui.Get("ViewPreviousNote") : Ui.Get("ViewPreviousTitle");
}
