using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.System;

namespace Dayplify;

public sealed partial class MainWindow
{
    private DateTimeOffset? quickDue, quickAlarm, editDue, editAlarm;
    private int quickDueRevision, quickAlarmRevision;

    private static string DayLabel(DateTimeOffset date, bool inSentence = false)
    {
        var today = DateTime.Today;
        var relative = (date.Date - today).Days switch
        {
            0 => Ui.Get("Today"),
            1 => Ui.Get("Tomorrow"),
            -1 => Ui.Get("Yesterday"),
            _ => null
        };
        if (relative is null) return Ui.Date(date, date.Year != today.Year);
        return inSentence ? relative.ToLower(System.Globalization.CultureInfo.CurrentCulture) : relative;
    }

    private void QuickEntryTapped(object sender, TappedRoutedEventArgs e)
    {
        // Keep the padding around the centered editor clickable.
        if (ReferenceEquals(e.OriginalSource, QuickEntry))
            Entry.Focus(FocusState.Pointer);
    }

    private void QuickFocusChanged(object sender, RoutedEventArgs e) =>
        DispatcherQueue.TryEnqueue(UpdateQuickTools);

    private void EntryChanged(object sender, TextChangedEventArgs e) => UpdateQuickTools();

    private void UpdateQuickEntryTips()
    {
        if (QuickEntry.Visibility != Visibility.Visible) return;
        var destination = Ui.F("AddTaskToListTip", ListName(view));
        ToolTipService.SetToolTip(Entry, $"{destination} (Ctrl + N)");
        ToolTipService.SetToolTip(AddButton, destination);
    }

    private void UpdateQuickTools()
    {
        if (QuickTools == null || Shell.XamlRoot == null)
            return;
        if (quickNeedsList && !HasQuickDraft) ClearQuickListWarning();
        var focus = FocusManager.GetFocusedElement(Shell.XamlRoot) as DependencyObject;
        while (focus != null && focus != QuickEntry)
            focus = VisualTreeHelper.GetParent(focus);
        var choosing = QuickDueButton.Flyout?.IsOpen == true || QuickAlertButton.Flyout?.IsOpen == true;
        var active = choosing || focus == QuickEntry || Entry.Text.Length > 0 || quickDue != null || quickAlarm != null;
        if (active == (QuickTools.Visibility == Visibility.Visible)) return;
        QuickTools.Visibility = active ? Visibility.Visible : Visibility.Collapsed;
    }

    private void QuickKey(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key != VirtualKey.Escape || composingBox == Entry)
            return;
        e.Handled = true;
        Entry.Text = "";
        ResetQuickSchedule();
        if (!Rows.Focus(FocusState.Programmatic))
            MoreButton.Focus(FocusState.Programmatic);
    }

    private void ResetQuickSchedule()
    {
        quickDue = quickAlarm = null;
        UpdateSchedule();
    }

    private void UpdateQuickLabels()
    {
        // A blank label still reserves the StackPanel gap beside its icon.
        bool room = Workspace.ActualWidth >= 440;
        QuickDueLabel.Visibility = room && quickDue.HasValue ? Visibility.Visible : Visibility.Collapsed;
        QuickAlertLabel.Visibility = room && quickAlarm.HasValue ? Visibility.Visible : Visibility.Collapsed;
        QuickDueMark.Visibility = !room && quickDue.HasValue ? Visibility.Visible : Visibility.Collapsed;
        QuickAlertMark.Visibility = !room && quickAlarm.HasValue ? Visibility.Visible : Visibility.Collapsed;
    }

    private void UpdateSchedule()
    {
        Entry.PlaceholderText = view == "planned" && quickDue == null && quickAlarm == null
            ? Ui.Get("AddATaskDueToday") : Ui.Get("AddATask");
        QuickDueLabel.Text = quickDue is { } d ? DayLabel(d) : "";
        QuickAlertLabel.Text = quickAlarm is { } clock ? Ui.Time(clock) : "";
        UpdateQuickLabels();
        var dueTip = quickDue is { } due ? Ui.F("WhenDue", DayLabel(due, inSentence: true)) : Ui.Get("AddDueDate");
        var alertTip = quickAlarm is { } alarm ? Ui.F("RemindAt", DayLabel(alarm, inSentence: true), Ui.Time(alarm)) : Ui.Get("RemindMe");
        ToolTipService.SetToolTip(QuickDueButton, dueTip);
        ToolTipService.SetToolTip(QuickAlertButton, alertTip);
        AutomationProperties.SetName(QuickDueButton, dueTip);
        AutomationProperties.SetName(QuickAlertButton, alertTip);
        ClearDue.Visibility = editDue.HasValue ? Visibility.Visible : Visibility.Collapsed;
        ClearAlert.Visibility = editAlarm.HasValue ? Visibility.Visible : Visibility.Collapsed;
        ShowScheduleState(DueButton, editDue.HasValue, editDue?.Date < DateTime.Today && DetailDone.IsChecked != true);
        ShowScheduleState(AlertButton, editAlarm.HasValue);
        DueText.Text = editDue is { } day ? Ui.F("WhenDue", DayLabel(day, inSentence: true)) : Ui.Get("AddDueDate");
        AlertText.Text = editAlarm is { } time ? Ui.F("RemindAt", DayLabel(time, inSentence: true), Ui.Time(time)) : Ui.Get("RemindMe");
        UpdateQuickTools();
    }

    private void ShowScheduleState(Button button, bool active, bool overdue = false)
    {
        if (active)
            button.Foreground = (Brush)Shell.Resources[overdue ? "Overdue" : "ListAccent"];
        else
            button.ClearValue(Control.ForegroundProperty);
    }

    private void ClearSchedule(object sender, RoutedEventArgs e)
    {
        var button = ReferenceEquals(sender, ClearDue) ? DueButton : AlertButton;
        SetSchedule(button, null);
        button.Focus(FocusState.Programmatic);
    }

    private void SetSchedule(Button button, DateTimeOffset? value)
    {
        switch (KeyOf(button))
        {
            case "quick-date": quickDue = value; quickDueRevision++; break;
            case "quick-alert": quickAlarm = value; quickAlarmRevision++; break;
            case "edit-date": editDue = value; break;
            case "edit-alert": editAlarm = value; break;
        }
        UpdateSchedule();
        if (button == QuickDueButton || button == QuickAlertButton)
            Entry.Focus(FocusState.Programmatic);
        else
            ScheduleSave();
    }

    private void BindScheduleMenu(Button button)
    {
        var quick = button == QuickDueButton || button == QuickAlertButton;
        var menu = new MenuFlyout
        {
            Placement = quick ? FlyoutPlacementMode.TopEdgeAlignedRight : FlyoutPlacementMode.BottomEdgeAlignedLeft
        };
        menu.Opening += (_, _) => PopulateSchedule(button, menu);
        if (quick)
            menu.Closed += (_, _) => UpdateQuickTools();
        button.Flyout = menu;
    }

    private void PopulateSchedule(Button button, MenuFlyout menu)
    {
        var reminder = button == QuickAlertButton || button == AlertButton;
        DateTimeOffset? Current() => KeyOf(button) switch
        {
            "quick-date" => quickDue,
            "quick-alert" => quickAlarm,
            "edit-date" => editDue,
            _ => editAlarm
        };
        var selected = Current();
        var task = selection;
        void Apply(DateTimeOffset? value)
        {
            // A background refresh can replace the editor's revision while the
            // flyout or its dialog still shows the previous date or reminder.
            if ((button == DueButton || button == AlertButton) && (selection != task || Current() != selected))
            {
                Message(Ui.Get("ScheduleChanged"));
                return;
            }
            SetSchedule(button, value);
        }

        menu.Items.Clear();
        void Option(string title, string glyph, Action action)
        {
            var item = new MenuFlyoutItem { Text = title, Icon = new FontIcon { Glyph = glyph } };
            item.Click += (_, _) => action();
            menu.Items.Add(item);
        }

        var today = DateTime.Today;
        var monday = today.AddDays(7 - ((int)today.DayOfWeek + 6) % 7);
        var nextDay = today.AddDays(1);
        if (reminder)
        {
            var later = DateTimeOffset.UtcNow.AddHours(1).ToLocalTime();
            later = later.AddTicks(-(later.Ticks % TimeSpan.TicksPerMinute));
            if (later.Date == today)
                Option(Ui.F("LaterToday", Ui.Time(later)), "\uE823", () => Apply(later));
            Option(Ui.F("TomorrowAt", Ui.Time(nextDay.AddHours(9))), "\uE8F5", () => Apply(nextDay.AddHours(9)));
            Option(Ui.F("MondayAt", Ui.Time(monday.AddHours(9))), "\uE8C0", () => Apply(monday.AddHours(9)));
        }
        else
        {
            Option(Ui.Get("Today"), "\uE8D1", () => Apply(today));
            Option(Ui.Get("Tomorrow"), "\uE8F5", () => Apply(nextDay));
            Option(Ui.Get("NextMonday"), "\uE8C0", () => Apply(monday));
        }
        menu.Items.Add(new MenuFlyoutSeparator());
        Option(reminder ? Ui.Get("PickADateAndTime") : Ui.Get("PickADate"), "\uE787",
            () => DispatcherQueue.TryEnqueue(async () => await Safe(() => PickSchedule(selected, reminder, Apply))));
        if (selected != null)
            Option(reminder ? Ui.Get("RemoveReminder") : Ui.Get("RemoveDueDate"), "\uE74D", () => Apply(null));
    }

    private async Task PickSchedule(DateTimeOffset? current, bool reminder, Action<DateTimeOffset?> apply)
    {
        var initial = current ?? DateTimeOffset.Now;
        var panel = new StackPanel { Spacing = 12 };
        var calendar = new CalendarView { Language = Shell.Language, SelectionMode = CalendarViewSelectionMode.Single };
        // CalendarView accepts an out-of-range selection but displays the nearest
        // allowed month. Include the year of an imported date before opening it.
        if (initial.Year < calendar.MinDate.Year) calendar.MinDate = CalendarDay(new DateTime(initial.Year, 1, 1));
        if (initial.Year > calendar.MaxDate.Year) calendar.MaxDate = CalendarDay(new DateTime(initial.Year, 12, 31));
        calendar.SetDisplayDate(initial);
        calendar.SelectedDates.Add(initial);
        panel.Children.Add(calendar);
        TimePicker? time = null;
        if (reminder)
        {
            time = new TimePicker
            {
                HorizontalAlignment = HorizontalAlignment.Stretch,
                Language = Shell.Language,
                ClockIdentifier = Ui.TwelveHour ? "12HourClock" : "24HourClock",
                Time = current?.TimeOfDay ?? TimeSpan.FromHours(9)
            };
            panel.Children.Add(time);
        }
        var dialog = Dialog(reminder ? Ui.Get("PickADateAndTime") : Ui.Get("PickADueDate"), panel, Ui.Get("OK"));
        calendar.SelectedDatesChanged += (_, _) => dialog.IsPrimaryButtonEnabled = calendar.SelectedDates.Count == 1;
        if (await dialog.ShowAsync() != ContentDialogResult.Primary || calendar.SelectedDates.Count == 0)
            return;
        var value = calendar.SelectedDates[0].Date.Add(time?.Time ?? TimeSpan.Zero);
        if (reminder && TimeZoneInfo.Local.IsInvalidTime(value))
        {
            Message(Ui.Get("InvalidLocalTime"));
            return;
        }
        apply(reminder ? PickedReminder(value, current, TimeZoneInfo.Local) : CalendarDay(value));
    }

    private static DateTimeOffset PickedReminder(DateTime value, DateTimeOffset? current, TimeZoneInfo zone)
    {
        if (current is { } saved)
        {
            // The picker cannot show seconds. Preserve an untouched instant,
            // and keep the same occurrence when editing within a repeated hour.
            if (saved.Date == value.Date && saved.Hour == value.Hour && saved.Minute == value.Minute)
                return saved;
            if (zone.IsAmbiguousTime(value) && zone.GetAmbiguousTimeOffsets(value).Contains(saved.Offset))
                return new DateTimeOffset(value, saved.Offset);
        }
        return new DateTimeOffset(value, zone.GetUtcOffset(value));
    }
}
