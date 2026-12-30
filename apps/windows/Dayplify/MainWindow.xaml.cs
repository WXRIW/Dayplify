using System.Globalization;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.System;

namespace Dayplify;

// Thumb is sealed. Its parent supplies the resize cursor without changing
// the cursor of the window or replacing WinUI's pointer capture and drag.
public sealed partial class PaneResizeArea : Grid
{
    public PaneResizeArea() => ProtectedCursor = Microsoft.UI.Input.InputSystemCursor.Create(
        Microsoft.UI.Input.InputSystemCursorShape.SizeWestEast);
}

public sealed partial class MainWindow : Window
{
    private readonly Accounts accounts = new(App.DataRoot);
    private Core core;
    private List<Item> tasks = [], lists = [], listGroups = [];
    private Dictionary<string, Item> listsById = [];
    private HashSet<string> cached = [];
    private string view = "today", query = "", day = Today;
    private string? selection;
    private Core.Login? login;
    private bool syncing, ready, loadingWorkspace, focusSearchAfterOpen, showingSyncIssue;
    private DateTimeOffset? lastSync;
    private string? syncError;
    private int pending, waiting, order;
    private readonly DispatcherTimer timer = new() { Interval = TimeSpan.FromSeconds(20) };
    private readonly DispatcherTimer dismiss = new() { Interval = TimeSpan.FromSeconds(6) };
    private static string Today => DateTime.Today.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);
    private static string DateLabel => Ui.TodayLabel;

    public MainWindow()
    {
        core = accounts.Open(null);
        InitializeComponent();
        Shell.ActualThemeChanged += (_, _) =>
        {
            ApplyListColor();
            UpdateEmptyArt();
        };
        themeSettings = Microsoft.UI.System.ThemeSettings.CreateForWindowId(AppWindow.Id);
        themeSettings.Changed += ContrastChanged;
        Closed += (_, _) => themeSettings.Changed -= ContrastChanged;
        BindScheduleMenu(QuickDueButton);
        BindScheduleMenu(QuickAlertButton);
        BindScheduleMenu(DueButton);
        BindScheduleMenu(AlertButton);
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitle);
        AppWindow.SetIcon(Path.Combine(AppContext.BaseDirectory, "Assets", "Dayplify.ico"));
        AppTitle.PaneToggleRequested += (_, _) => Navigation.IsPaneOpen = !Navigation.IsPaneOpen;
        Shell.SizeChanged += (_, _) => UpdateNavigationWidth();
        Split.RegisterPropertyChangedCallback(SplitView.IsPaneOpenProperty, (_, _) => UpdateNavigationWidth());
        Split.RegisterPropertyChangedCallback(UIElement.VisibilityProperty, (_, _) => UpdateNavigationWidth());
        Navigation.RegisterPropertyChangedCallback(NavigationView.IsPaneOpenProperty, (_, _) => UpdateCompactNavigation());
        AppTitle.BackRequested += (_, _) => BackFromSettings();
        var back = new KeyboardAccelerator { Key = VirtualKey.Left, Modifiers = VirtualKeyModifiers.Menu };
        back.Invoked += (_, e) =>
        {
            if (CurrentSettings == null) return;
            e.Handled = true;
            BackFromSettings();
        };
        Shell.KeyboardAccelerators.Add(back);
        // The DWM backdrop is outside XAML's render target. Use WinUI's theme
        // fallback on hosts without Mica and for off-screen UI captures.
        if (App.IsAutomated || !Microsoft.UI.Composition.SystemBackdrops.MicaController.IsSupported())
            BackdropFallback.Visibility = Visibility.Visible;
        dismiss.Tick += (_, _) => { Notice.IsOpen = false; dismiss.Stop(); };
        Notice.Closed += (_, _) => DispatcherQueue.TryEnqueue(async () => await Safe(CheckReminders));
        timer.Tick += async (_, _) => await Safe(async () =>
        {
            if (Today != day)
            {
                day = Today;
                UpdateSchedule();
                Render();
            }
            await CheckReminders();
            if (login != null)
                await Sync(false);
        });
        foreach (var editor in new[] { ListTitleEditor, Entry, EditTitle, EditNotes, StepInput })
        {
            editor.TextCompositionStarted += CompositionStarted;
            editor.TextCompositionEnded += CompositionEnded;
        }
        // TextChanging runs synchronously, even if a draft is cleared and
        // retyped with identical text before an earlier save resumes.
        Entry.TextChanging += (_, _) => quickTitleRevision++;
        StepInput.TextChanging += (_, _) => stepInputRevision++;
        saveTimer.Tick += async (_, _) =>
        {
            saveTimer.Stop();
            await Safe(() => SaveChanges(automatic: true));
        };
        Closed += (_, _) => { timer.Stop(); dismiss.Stop(); saveTimer.Stop(); };
        AppWindow.Closing += ConfirmClose;
        var save = new KeyboardAccelerator { Key = VirtualKey.S, Modifiers = VirtualKeyModifiers.Control };
        save.Invoked += async (_, e) =>
        {
            if (selection != null || nameEdit != null)
            {
                e.Handled = true;
                await Safe(() => nameEdit != null ? EndNameEdit(cancel: false) : SaveChanges());
            }
        };
        Shell.KeyboardAccelerators.Add(save);
        var newList = new KeyboardAccelerator { Key = VirtualKey.L, Modifiers = VirtualKeyModifiers.Control };
        newList.Invoked += async (_, e) =>
        {
            e.Handled = true;
            await Safe(CreateList);
        };
        Shell.KeyboardAccelerators.Add(newList);
        var focus = new KeyboardAccelerator { Key = VirtualKey.N, Modifiers = VirtualKeyModifiers.Control };
        focus.Invoked += async (_, e) =>
        {
            e.Handled = true;
            await Safe(async () =>
            {
                LeaveSettings();
                if (QuickEntry.Visibility != Visibility.Visible) await Go("today");
                Entry.Focus(FocusState.Keyboard);
            });
        };
        Shell.KeyboardAccelerators.Add(focus);
        var find = new KeyboardAccelerator { Key = VirtualKey.F, Modifiers = VirtualKeyModifiers.Control };
        find.Invoked += (_, e) =>
        {
            e.Handled = true;
            FocusSearch();
        };
        Shell.KeyboardAccelerators.Add(find);
        WindowPlacement.Initialize(this);
    }

    private bool confirmingClose;
    private async Task<bool> ConfirmDiscard(Exception error, string action)
    {
        var dialog = Dialog(Ui.Get("CouldntSaveYourChanges"), error.Message, Ui.Get(action));
        dialog.CloseButtonText = Ui.Get("KeepEditing");
        dialog.DefaultButton = ContentDialogButton.Close;
        return await dialog.ShowAsync() == ContentDialogResult.Primary;
    }

    private void ConfirmClose(AppWindow sender, AppWindowClosingEventArgs e)
    {
        if (!HasPendingEdits && submissions.Count == 0) return;
        e.Cancel = true;
        if (confirmingClose) return;
        confirmingClose = true;
        var submitted = Task.WhenAll(submissions);
        DispatcherQueue.TryEnqueue(async () => await Safe(async () =>
        {
            try
            {
                await submitted;
                await SaveChanges();
                if (!HasPendingEdits && submissions.Count == 0) Close();
            }
            catch (Exception ex) when (!App.IsAutomated)
            {
                if (await ConfirmDiscard(ex, "DiscardChangesAndExit"))
                {
                    nameEdit = null;
                    ClearSelection();
                    Close();
                }
            }
            finally { confirmingClose = false; }
        }));
    }

    private async void LoadedShell(object sender, RoutedEventArgs e)
    {
        if (ready)
            return;
        ready = true;
        UpdateCompactNavigation();
        if (Navigation.SettingsItem is NavigationViewItem settings)
            settings.Content = Ui.Get("Settings");
        await Safe(async () =>
        {
            LoadPreferences();
            loadingWorkspace = true;
            try
            {
                login = accounts.Load().Active;
                var (workspace, snapshot) = await accounts.LoadWorkspace(login);
                core = workspace;
                LoadSnapshot(snapshot);
            }
            catch (Exception ex) when (!App.IsAutomated && (ex is IOException or System.Security.Cryptography.CryptographicException
                or System.Text.Json.JsonException or InvalidDataException || login != null))
            {
                login = null;
                var (workspace, snapshot) = await accounts.LoadWorkspace(null);
                core = workspace;
                LoadSnapshot(snapshot);
                Message(Ui.F("AccountLoadError", ex.Message), true);
            }
            finally { loadingWorkspace = false; }
            if (App.IsAutomated) return;
            timer.Start();
            if (login != null)
                await Sync(false);
            await CheckReminders();
        });
        RunAutomation();
    }

    partial void RunAutomation();

    private void FocusSearch()
    {
        if (CurrentSettings is { IsBusy: true }) return;
        LeaveSettings();
        if (Navigation.IsPaneOpen)
            Search.Focus(FocusState.Keyboard);
        else
        {
            focusSearchAfterOpen = true;
            Navigation.IsPaneOpen = true;
        }
    }

    private void PaneOpened(NavigationView sender, object args)
    {
        if (focusSearchAfterOpen)
        {
            focusSearchAfterOpen = false;
            Search.Focus(FocusState.Keyboard);
        }
    }

    private static T? FindChild<T>(DependencyObject parent, string? name = null) where T : FrameworkElement
    {
        if (parent is T control && (name == null || control.Name == name))
            return control;
        for (int i = 0; i < VisualTreeHelper.GetChildrenCount(parent); i++)
            if (FindChild<T>(VisualTreeHelper.GetChild(parent, i), name) is { } match)
                return match;
        return null;
    }

    private ScrollViewer? sidebarScroll;
    private NavigationViewItemSeparator? footerSeparator;
    private long sidebarHeightToken;

    private void SidebarSeparatorsLoaded(object sender, RoutedEventArgs e)
    {
        // NavigationView already places a separator above its fixed footer.
        sidebarScroll = FindChild<ScrollViewer>(Navigation, "MenuItemsScrollViewer");
        if (sidebarScroll == null) return;
        footerSeparator = FindChild<NavigationViewItemSeparator>(Navigation, "VisualItemsSeparator");
        sidebarScroll.ViewChanged += SidebarViewChanged;
        sidebarScroll.SizeChanged += SidebarSizeChanged;
        // Resizing the window or adding a list can change overflow without scrolling.
        sidebarHeightToken = sidebarScroll.RegisterPropertyChangedCallback(
            ScrollViewer.ScrollableHeightProperty, (_, _) => UpdateSidebarSeparators());
        UpdateSidebarSeparators();
    }

    private void SidebarSeparatorsUnloaded(object sender, RoutedEventArgs e)
    {
        if (sidebarScroll == null) return;
        sidebarScroll.ViewChanged -= SidebarViewChanged;
        sidebarScroll.SizeChanged -= SidebarSizeChanged;
        sidebarScroll.UnregisterPropertyChangedCallback(ScrollViewer.ScrollableHeightProperty, sidebarHeightToken);
        sidebarScroll = null;
        footerSeparator = null;
    }

    private void SidebarViewChanged(object? sender, ScrollViewerViewChangedEventArgs e) => UpdateSidebarSeparators();

    private void SidebarSizeChanged(object sender, SizeChangedEventArgs e)
    {
        if (e.NewSize.Width != e.PreviousSize.Width)
            RestoreExpandedList();
    }

    private void RestoreExpandedList()
    {
        // A previous pane-close animation can finish after a fast breakpoint
        // reversal and leave WinUI's list in ListSizeCompact inside an open pane.
        bool Stale() => Navigation.DisplayMode == NavigationViewDisplayMode.Expanded &&
            Navigation.IsPaneOpen && sidebarScroll is { ActualWidth: > 0 } menu &&
            menu.ActualWidth <= Navigation.CompactPaneLength;
        if (!Stale()) return;
        DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () =>
        {
            if (Stale()) VisualStateManager.GoToState(Navigation, "ListSizeFull", false);
        });
    }

    private void UpdateSidebarSeparators()
    {
        if (sidebarScroll is not { } menu) return;
        // Keep the viewport stable at both ends, even as each line disappears.
        SearchSeparator.Opacity = menu.VerticalOffset > 0 ? 1 : 0;
        if (footerSeparator != null)
            footerSeparator.Opacity = menu.VerticalOffset < menu.ScrollableHeight ? 1 : 0;
    }

    private void DetailsSplitLoaded(object sender, RoutedEventArgs e)
    {
        // To Do slides the overlay only. WinUI's inline storyboard also translates
        // the entire list by the pane width. Keep the native states and layout.
        if (VisualTreeHelper.GetChildrenCount(Split) == 0 ||
            VisualTreeHelper.GetChild(Split, 0) is not FrameworkElement root) return;
        var modes = VisualStateManager.GetVisualStateGroups(root)
            .FirstOrDefault(group => group.Name == "DisplayModeStates");
        if (modes == null) return;
        foreach (var transition in modes.Transitions.ToArray())
            if ((transition.From, transition.To) is ("Closed", "OpenInlineRight") or ("OpenInlineRight", "Closed"))
                modes.Transitions.Remove(transition);
    }

    private Windows.Graphics.SizeInt32 detailLayoutSize;
    private double detailWidth = 360;
    private const double DockedDetailsWidth = 920;
    private bool compactNavigation;

    private void UpdateNavigationWidth()
    {
        // Base the breakpoint on the expanded sidebar, never on the width we
        // just reclaimed by collapsing it. Dragging the splitter must be stable.
        var width = Shell.ActualWidth;
        if (width <= 0) return;
        bool docked = width >= DockedDetailsWidth && Split.IsPaneOpen && Split.Visibility == Visibility.Visible;
        Navigation.OpenPaneLength = width >= 1240 || Split.Visibility == Visibility.Collapsed ? 280 : 248;
        const double taskColumn = 420, divider = 1;
        double threshold = docked ? Navigation.OpenPaneLength + divider + taskColumn + detailWidth : 780;
        if (Navigation.ExpandedModeThresholdWidth == threshold) return;
        bool wasExpanded = width >= Navigation.ExpandedModeThresholdWidth;
        Navigation.ExpandedModeThresholdWidth = threshold;
        // Dismissing the flyout manually can leave the pane closed even after
        // the splitter has moved far enough for an expanded sidebar.
        if (wasExpanded != (width >= threshold))
            Navigation.IsPaneOpen = width >= threshold;
    }

    private void DetailGripDragged(object sender, Microsoft.UI.Xaml.Controls.Primitives.DragDeltaEventArgs e)
    {
        var previous = Split.OpenPaneLength;
        ResizeDetails(previous - e.HorizontalChange);
        if (previous != Split.OpenPaneLength && Split.OpenPaneLength is MinDetailWidth or MaxDetailWidth)
            TaskHaptics.Pulse();
    }

    private const double MinDetailWidth = 280, MaxDetailWidth = 440;

    private void ResizeDetails(double width)
    {
        detailWidth = Math.Clamp(width, MinDetailWidth, MaxDetailWidth);
        UpdateNavigationWidth();
        UpdatePaneWidth(Split.ActualWidth);
    }

    private void UpdatePaneWidth(double available)
    {
        const double minimumListWidth = 280;
        bool inline = Split.DisplayMode == SplitViewDisplayMode.Inline;
        // Respect the requested width again when the window is widened.
        double limit = inline ? Math.Max(MinDetailWidth, available - minimumListWidth) : available;
        Split.OpenPaneLength = Math.Clamp(Math.Min(available, limit), 1, detailWidth);
        GripPosition.X = GripArea.Width / 2 - Split.OpenPaneLength;

        // The native task container adds another 4 DIPs on both sides.
        // Use the full split width to keep the left edge steady when opening a task.
        double inset = available switch { < 500 => 12, < 1000 => 20, _ => 32 };
        ListHeader.Margin = new Thickness(inset, available < 500 ? 14 : 20, inset, 8);
        TaskArea.Margin = new Thickness(inset, 0, inset, 18);
        QuickEntry.Margin = new Thickness(inset + 4, 8, inset + 4, 16);
        UpdateListPadding();
    }

    private void SplitResized(object sender, SizeChangedEventArgs e)
    {
        // The breakpoint refers to the window, before deducting the sidebar.
        var mode = Shell.ActualWidth >= DockedDetailsWidth ? SplitViewDisplayMode.Inline : SplitViewDisplayMode.Overlay;
        if (Split.DisplayMode != mode) Split.DisplayMode = mode;
        UpdatePaneWidth(e.NewSize.Width);
        var size = AppWindow.ClientSize;
        if (Split.IsPaneOpen && mode == SplitViewDisplayMode.Overlay)
        {
            // The platform may request light dismissal after this layout pass.
            DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () =>
            {
                if (AppWindow.ClientSize == size) detailLayoutSize = size;
            });
        }
        else detailLayoutSize = size;
    }

    private void ListOverlayResized(object sender, SizeChangedEventArgs e) => UpdateListPadding();

    private void UpdateListPadding()
    {
        // The last task must scroll clear of the overlay, including with scaled text.
        var bottom = QuickEntry.Visibility == Visibility.Visible
            ? QuickEntry.ActualHeight + QuickEntry.Margin.Bottom + 18 : 24;
        HeaderSpacer.Height = HeaderBackdrop.ActualHeight;
        Rows.Padding = new Thickness(ListHeader.Margin.Left, 0, ListHeader.Margin.Right, bottom);
    }

    private void NavigationModeChanged(NavigationView sender, NavigationViewDisplayModeChangedEventArgs args)
    {
        AppTitle.IsPaneToggleButtonVisible = args.DisplayMode != NavigationViewDisplayMode.Expanded;
        UpdateCompactNavigation();
    }

    private void UpdateCompactNavigation()
    {
        if (!ready) return;
        RestoreExpandedList();
        bool compact = Navigation.DisplayMode == NavigationViewDisplayMode.Compact && !Navigation.IsPaneOpen;
        if (compactNavigation == compact) return;
        compactNavigation = compact;
        NewListLabel.Visibility = NewGroupNav.Visibility = compact ? Visibility.Collapsed : Visibility.Visible;
        foreach (var entry in ListEntries)
        {
            if (entry.InfoBadge != null)
                entry.InfoBadge.Visibility = compact ? Visibility.Collapsed : Visibility.Visible;
            if (entry.Tag is string key && listsById.TryGetValue(key, out var list))
                UpdateListIcon(entry, list);
        }
        ApplyNavigationColors();
    }

    private void WorkspaceResized(object sender, SizeChangedEventArgs e)
    {
        UpdateQuickLabels();
    }

    private async void Navigate(NavigationView sender, NavigationViewItemInvokedEventArgs args)
    {
        var key = args.IsSettingsInvoked ? "settings" : args.InvokedItemContainer?.Tag as string;
        // WinUI toggles group headers. Leave the pane and current list open.
        if (key == null || key.StartsWith("group:")) return;
        if (CurrentSettings is { IsBusy: true })
        {
            DispatcherQueue.TryEnqueue(SelectNavigation);
            return;
        }
        if (sender.DisplayMode != NavigationViewDisplayMode.Expanded)
            sender.IsPaneOpen = false;
        switch (key)
        {
            case string add when add.StartsWith("new:"):
                await Safe(() => CreateList(add[4..]));
                break;
            case "settings":
                await Safe(OpenSettings);
                break;
            default:
                LeaveSettings();
                await Safe(() => Go(key));
                break;
        }
    }

    private void SearchSubmitted(AutoSuggestBox sender, AutoSuggestBoxQuerySubmittedEventArgs args)
    {
        if (CurrentSettings is { IsBusy: true }) return;
        LeaveSettings();
        if (Navigation.DisplayMode != NavigationViewDisplayMode.Expanded)
            Navigation.IsPaneOpen = false;
        if (Rows.Items.Count > 0 && query.Length > 0)
            Rows.Focus(FocusState.Keyboard);
    }

    private IEnumerable<NavigationViewItem> ListEntries => Navigation.MenuItems
        .OfType<NavigationViewItem>().SelectMany(item => item.Tag is string key && key.StartsWith("group:")
            ? item.MenuItems.OfType<NavigationViewItem>().Where(child => child.SelectsOnInvoked)
            : new[] { item });

    private NavigationViewItem? ActiveListItem => ListEntries.FirstOrDefault(item => item.Tag as string == view);

    private void SelectNavigation() => Navigation.SelectedItem =
        CurrentSettings != null ? Navigation.SettingsItem : query.Length > 0 ? null : ActiveListItem;

    private void UpdateNavigation(List<Item> active)
    {
        var items = Navigation.MenuItems;
        var byGroup = lists.Where(l => !l.Deleted).ToLookup(l => l.Text("group"));
        var groups = items.OfType<NavigationViewItem>()
            .Where(i => i.Tag is string key && key.StartsWith("group:"))
            .ToDictionary(i => ((string)i.Tag)[6..]);
        int index = items.IndexOf(items.OfType<NavigationViewItemSeparator>().Last()) + 1;
        foreach (var group in listGroups)
        {
            bool added = !groups.Remove(group.Id, out var header);
            header ??= CreateGroupEntry(group.Id);
            header.Content = group.Title;
            AutomationProperties.SetName(header, group.Title);
            var expanded = added || header.IsExpanded;
            UpdateListEntries(header.MenuItems, byGroup[group.Id], group.Id);
            if (added) items.Insert(index, header);
            header.IsExpanded = expanded;
            index++;
        }
        foreach (var removed in groups.Values) items.Remove(removed);
        UpdateListEntries(items, byGroup[null], null);
        // Count custom lists once instead of rescanning the entire library
        // for each sidebar entry on every keystroke in Search.
        var listCounts = active.Where(t => !t.Done).CountBy(VisibleList).ToDictionary();
        foreach (var entry in ListEntries)
        {
            var key = (string)entry.Tag;
            int count = key == "trash" ? tasks.Count(Recent) + lists.Count(Recent) :
                key == "inbox" || listsById.ContainsKey(key) ? listCounts.GetValueOrDefault(key) :
                active.Count(t => Matches(t, key) && (!t.Done || key == "done"));
            if (count == 0)
                entry.InfoBadge = null;
            else
            {
                entry.InfoBadge ??= new InfoBadge { Style = (Style)Shell.Resources["ListCount"] };
                entry.InfoBadge.Value = count;
                entry.InfoBadge.Visibility = compactNavigation ? Visibility.Collapsed : Visibility.Visible;
            }
        }
        SelectNavigation();
    }

    private void UpdateListEntries(IList<object> items, IEnumerable<Item> visibleLists, string? groupId)
    {
        var ids = visibleLists.Select(l => l.Id).ToHashSet();
        var existing = new Dictionary<string, NavigationViewItem>();
        foreach (var entry in items.OfType<NavigationViewItem>().ToArray())
        {
            if (entry.Tag is not string key) continue;
            if (ids.Contains(key)) existing[key] = entry;
            else if (Guid.TryParse(key, out _) || key.StartsWith("new:") && ids.Count > 0)
                items.Remove(entry);
        }
        if (groupId != null && items.Count == 0 && ids.Count == 0)
            items.Add(new NavigationViewItem
            {
                Tag = "new:" + groupId, Content = Ui.Get("NewList"),
                Icon = new SymbolIcon(Symbol.Add), SelectsOnInvoked = false
            });
        foreach (var list in visibleLists)
        {
            if (!existing.TryGetValue(list.Id, out var entry))
            {
                entry = CreateListEntry(list.Id);
                items.Add(entry);
            }
            if (entry.Content as string != list.ListLabel)
                entry.Content = list.ListLabel;
            UpdateListIcon(entry, list);
            AutomationProperties.SetName(entry, list.Title);
        }
    }

    private void UpdateListIcon(NavigationViewItem entry, Item list)
    {
        // NavigationView supplies the full name on hover. Nested items already
        // have labels in their flyout, so only abbreviate top-level lists.
        bool initial = compactNavigation && list.ListEmoji == null && list.Text("group") == null &&
            !string.IsNullOrWhiteSpace(list.ListLabel);
        var glyph = initial ? StringInfo.GetNextTextElement(list.ListLabel.TrimStart()) : list.ListEmoji ?? "\uE700";
        if (entry.Icon is FontIcon icon && icon.Glyph == glyph) return;
        entry.Icon = initial
            ? new FontIcon { Glyph = glyph, FontFamily = new FontFamily(Ui.MenuFont), FontSize = 14 }
            : list.ListEmoji == null
                ? new FontIcon { Glyph = glyph, FontSize = 16 }
                : new FontIcon { Glyph = glyph, FontFamily = ListChoice.EmojiFont, FontSize = 14, Height = 16 };
    }

    // A profile change must never interleave with a pending edit, picker,
    // attachment download, sync or timer callback from the old workspace.
    private int activeActions;
    private async Task Safe(Func<Task> action)
    {
        if (loadingWorkspace || managingAccounts || CurrentSettings is { IsBusy: true }) return;
        activeActions++;
        try
        {
            await action();
        }
        catch (Exception ex) when (!App.IsAutomated)
        {
            if (CurrentSettings is { } page) page.ShowError(ex.Message);
            else Message(ex.Message, true);
        }
        finally { activeActions--; }
    }
    private void Message(string text, bool error = false, Func<Task>? undo = null, bool syncIssue = false)
    {
        // A sync result must never replace a reminder or an active Undo action.
        if (syncIssue && Notice.IsOpen && !showingSyncIssue) return;
        showingSyncIssue = syncIssue;
        dismiss.Stop();
        Notice.Severity = error ? InfoBarSeverity.Error : InfoBarSeverity.Informational;
        Notice.Message = text;
        Notice.ActionButton = null;
        if (undo != null)
        {
            var restore = new Button { Content = Ui.Get("Undo") };
            restore.Click += async (_, _) => await Safe(async () => { Notice.IsOpen = false; await undo(); });
            Notice.ActionButton = restore;
        }
        else if (syncIssue)
        {
            var details = new HyperlinkButton { Content = Ui.Get("SyncDetails") };
            details.Click += async (_, _) => await Safe(async () =>
            {
                Notice.IsOpen = false;
                await OpenAccounts();
            });
            Notice.ActionButton = details;
        }
        Notice.IsOpen = true;
        if (!error || syncIssue)
            dismiss.Start();
    }
    private async Task Reload() => LoadSnapshot(await core.Run(new { op = "snapshot" }));

    private void LoadSnapshot(System.Text.Json.Nodes.JsonNode snap)
    {
        tasks = snap["tasks"]!.AsArray().Select(n => new Item(n!)).ToList();
        lists = snap["lists"]!.AsArray().Select(n => new Item(n!)).OrderBy(x => x.Created).ToList();
        listsById = lists.ToDictionary(l => l.Id);
        listGroups = snap["groups"]!.AsArray().Select(n => new Item(n!))
            .Where(g => !g.Deleted).OrderBy(g => g.Created).ToList();
        pending = snap["pending"]!.GetValue<int>();
        waiting = snap["waiting"]!.GetValue<int>();
        cached = snap["cached"]!.AsArray().Select(x => x!.GetValue<string>()).ToHashSet();
        Render();
        displayedRevision = null;
    }
    private string ListName(string id) => listsById.GetValueOrDefault(id)?.Title ?? Ui.Get("Tasks");
    // A task may arrive before its list during recovery. Only group it with
    // Tasks for display, keeping the original list reference for later pages.
    private string VisibleList(Item task) => listsById.ContainsKey(task.List) ? task.List : "inbox";
    private bool IsAvailable(Item t) => !t.Deleted && listsById.GetValueOrDefault(t.List)?.Deleted != true;
    private bool Recent(Item t) => t.DeletedAt > DateTimeOffset.UtcNow.AddDays(-30);
    private bool MyDay(Item t) => t.Text("day") == Today || (t.Text("due") == Today && t.Text("excluded_day") != Today);
    private async Task ToggleDay(Item t)
    {
        var remove = MyDay(t);
        await core.Edit(t.Id, new
        {
            day = remove ? null : Today,
            excluded_day = remove ? Today : null
        });
        await Reload();
    }
    private bool Matches(Item t, string key) => key switch
    {
        "today" => MyDay(t),
        "all" => true,
        "star" => t.Star,
        "done" => t.Done,
        "planned" => t.Text("due") != null || t.Text("remind") != null,
        "trash" => t.Deleted,
        _ => VisibleList(t) == key
    };
    private bool Found(Item t)
    {
        bool MatchesText(string? value) => value?.Contains(query, StringComparison.CurrentCultureIgnoreCase) == true;
        return MatchesText(t.Title) || MatchesText(t.Text("notes")) || MatchesText(ListName(t.List))
            || t.Children("step").Any(p => MatchesText(p.Value["title"]?.ToString()))
            || t.Children("file").Any(p => MatchesText(p.Value["name"]?.ToString()));
    }
    private void UpdateStatus()
    {
        AccountName.Text = login?.Username ?? Ui.Get("LocalWorkspace");
        AccountPicture.DisplayName = login?.Username ?? "";
        Status.Text = syncing ? Ui.Get("Syncing") : login == null ? Ui.Get("OnThisDeviceOnly") :
            syncError != null ? Ui.Get("OfflineRetrying") :
            waiting > 0 ? Ui.F("WaitingChanges", waiting) : pending > 0 ? Ui.Count("Pending", pending) :
            lastSync is { } time ? Ui.F("SyncedAt", Ui.Time(time)) : Ui.Get("AwaitingSync");
        SignInHint.Visibility = login == null ? Visibility.Visible : Visibility.Collapsed;
        var action = Ui.Get(login == null ? "SignInOrRegister" : "SyncSettings");
        AutomationProperties.SetName(AccountButton, string.Join(Ui.LabelSeparator, AccountName.Text, action));
        AutomationProperties.SetHelpText(AccountButton, Status.Text);
        ToolTipService.SetToolTip(AccountButton, Ui.F("AccountTip", AccountName.Text));
        CurrentSettings?.UpdateStatus(Status.Text);
    }
    private async Task Go(string key)
    {
        try { await SaveChanges(); }
        catch
        {
            DispatcherQueue.TryEnqueue(SelectNavigation);
            throw;
        }
        ClearSelection();
        query = "";
        view = key;
        Search.Text = "";
        // The quick-add draft follows the user to the chosen list, including its dates.
        ClearQuickListWarning();
        UpdateSchedule();
        completedHidden = false;
        Render();
        // Leading alignment would put the first task behind the fixed header.
        FindChild<ScrollViewer>(Rows)?.ChangeView(null, 0, null, true);
    }

    private bool completedHidden;
    private void ToggleCompleted(object sender, RoutedEventArgs e)
    {
        completedHidden = !completedHidden;
        Render();
    }

    private void Render()
    {
        var active = tasks.Where(IsAvailable).ToList();
        if (Guid.TryParse(view, out _) && !lists.Any(l => l.Id == view && !l.Deleted))
        {
            // A sync fallback is not an explicit choice of a new destination.
            quickNeedsList = HasQuickDraft;
            view = "inbox";
        }
        UpdateNavigation(active);
        UpdateScene();
        if (selection != null && tasks.Find(t => t.Id == selection) is { } selected)
            RefreshDetailActions(selected);

        bool searching = query.Length > 0, trash = view == "trash" && !searching;
        Heading.Text = searching ? $"“{query}”" : ActiveListItem?.Content.ToString() ?? ListName(view);
        QuickEntry.Visibility = trash || searching || view == "done" ? Visibility.Collapsed : Visibility.Visible;
        UpdateListPadding();
        ToolTipService.SetToolTip(MoreButton, Ui.Get(searching ? "SearchMoreTip" : trash ? "MoreOptions" : "ListOptions"));
        UpdateListHeading();
        UpdateQuickEntryTips();
        var filtered = searching ? active.Where(Found) : trash ? tasks.Where(Recent) : active.Where(t => Matches(t, view));
        Func<Item, string> secondary = order switch
        {
            1 => t => t.Star ? "0" : "1",
            2 => t => t.Text("due") ?? (reversed ? "" : "9999"),
            3 => t => t.Title,
            _ => _ => ""
        };
        var byStatus = filtered.OrderBy(t => t.Done);
        var ordered = reversed ? byStatus.ThenByDescending(secondary) : byStatus.ThenBy(secondary);
        var sorted = ordered.ThenByDescending(t => t.Created)
            .Select(t => DescribeTask(t, trash)).ToList();
        List<TaskGroup> groups = [];
        if (trash)
        {
            var removed = lists.Where(Recent).Select(l => new TaskRow
                { Id = l.Id, Title = l.ListLabel, ListEmoji = l.ListEmoji, Hints = new[] { new TaskHint(Ui.Get("List")) }, Deleted = true, IsList = true }).ToList();
            if (removed.Count > 0)
                groups.Add(new TaskGroup(Ui.Get("List"), removed));
            if (sorted.Count > 0)
                groups.Add(new TaskGroup(Ui.Get("Tasks"), sorted));
        }
        else if (view == "done" && !searching)
        {
            if (sorted.Count > 0)
                groups.Add(new TaskGroup("", sorted));
        }
        else
        {
            var unfinished = sorted.Where(t => !t.Done).ToList();
            var completed = sorted.Where(t => t.Done).ToList();
            if (unfinished.Count > 0)
                groups.Add(new TaskGroup("", unfinished));
            if (completed.Count > 0)
                groups.Add(new TaskGroup(Ui.Get("Completed"), completedHidden ? [] : completed, completed.Count, completedHidden));
        }
        int total = sorted.Count + (trash ? lists.Count(Recent) : 0);
        int done = sorted.Count(t => t.Done);
        Subheading.Text = searching ? (total == 0 ? "" : Ui.Count("Results", total)) :
            view == "today" ? (total == 0 ? DateLabel : Ui.F("MyDayProgress", DateLabel, done, total)) :
            total == 0 ? "" :
            trash ? Ui.Get("Retention") :
            view == "done" ? Ui.Count("Tasks", total) : Ui.F("Progress", total - done, done);
        Subheading.Visibility = Subheading.Text.Length == 0 ? Visibility.Collapsed : Visibility.Visible;
        ((Microsoft.UI.Xaml.Data.CollectionViewSource)Shell.Resources["TaskSource"]).Source = groups;
        Rows.SelectedItem = groups.SelectMany(g => g).FirstOrDefault(r => r.Id == selection);
        UpdateEmptyState(total == 0, active);
        UpdateStatus();
    }

    private TaskRow DescribeTask(Item item, bool trash)
    {
        var meta = new List<TaskHint>();
        if (view != VisibleList(item) || query.Length > 0)
            meta.Add(new(ListName(item.List)));
        if ((view != "today" || query.Length > 0) && MyDay(item))
            meta.Add(new(Ui.Get("MyDay"), "\uE706"));
        if (item.Text("due") is string due)
            meta.Add(Parsed(due) is { } date
                ? new(Ui.F("WhenDue", DayLabel(date, inSentence: true)), "\uE787", DayLabel(date), date.Date)
                : new(due, "\uE787"));
        if (item.Text("remind") is string alert && DateTimeOffset.TryParse(alert, out var time))
            meta.Add(new(Ui.F("ReminderFor", time.ToLocalTime().ToString("g")), "\uEA8F", $"{DayLabel(time.ToLocalTime())} {Ui.Time(time.ToLocalTime())}"));
        int files = item.Children("file").Count();
        if (files > 0)
            meta.Add(new(Ui.Count("FileCount", files), "\uE723", files == 1 ? "" : files.ToString()));
        var steps = item.Children("step").ToList();
        if (steps.Count > 0)
        {
            var progress = $"{steps.Count(p => p.Value["done"]!.GetValue<bool>())}/{steps.Count}";
            meta.Add(new(Ui.F("StepProgress", progress), "\uE9D5", progress));
        }
        if (!string.IsNullOrWhiteSpace(item.Text("notes")))
            meta.Add(new(Ui.Get("Notes"), "\uE70B", ""));
        if (item.Conflicts.Count > 0)
            meta.Add(new(Ui.Get("EarlierVersionsAvailable"), "\uE81C"));
        return new TaskRow
        {
            Id = item.Id, Title = item.Title, Done = item.Done, Starred = item.Star,
            InMyDay = MyDay(item), Deleted = trash, Hints = meta
        };
    }

    private async void TaskInvoked(object sender, ItemClickEventArgs e)
    {
        if (e.ClickedItem is not TaskRow row || row.Deleted)
        {
            DispatcherQueue.TryEnqueue(() => Rows.SelectedItem = null);
            return;
        }
        await Safe(() => OpenDetails(tasks.First(t => t.Id == row.Id)));
        if (selection != row.Id)
            DispatcherQueue.TryEnqueue(() => Rows.SelectedItem = Rows.Items.OfType<TaskRow>().FirstOrDefault(t => t.Id == selection));
    }

    private static string KeyOf(object sender) => (string)((FrameworkElement)sender).Tag;
    private async void ChangeCompletion(object sender, RoutedEventArgs e) => await Safe(async () =>
    {
        var box = (CheckBox)sender;
        try
        {
            bool done = box.IsChecked == true;
            await core.Field(KeyOf(box), "done", done);
            if (done) TaskHaptics.Pulse();
            await Reload();
        }
        catch
        {
            box.IsChecked = !box.IsChecked;
            throw;
        }
    });

    private async void ChangeStar(object sender, RoutedEventArgs e) => await Safe(async () =>
    {
        var task = tasks.First(t => t.Id == KeyOf(sender));
        var star = sender as CheckBox;
        try
        {
            bool important = star?.IsChecked ?? !task.Star;
            await core.Field(task.Id, "star", important);
            if (important) TaskHaptics.Pulse();
            await Reload();
        }
        catch
        {
            if (star != null)
                star.IsChecked = task.Star;
            throw;
        }
    });

    private async void ChangeDay(object sender, RoutedEventArgs e) => await Safe(async () =>
    {
        var id = KeyOf(sender);
        await ToggleDay(tasks.First(t => t.Id == id));
    });

    private async void RestoreItem(object sender, RoutedEventArgs e) => await Safe(async () =>
    {
        var id = KeyOf(sender);
        var list = lists.Find(l => l.Id == id);
        var item = list ?? tasks.First(t => t.Id == id);
        if (await SetDeleted(list == null ? "task" : "list", id, false, item.Heads) == null) return;
        await Reload();
        Message(Ui.F("RestoredName", item.Title));
    });
}
