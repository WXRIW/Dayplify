import SwiftUI

// Reserve the same columns for task controls, quick entry and steps.
enum TaskColumns {
    #if os(iOS)
    static let control: CGFloat = 44
    static let spacing: CGFloat = 4
    static let textInset: CGFloat = 16

    // Center the checkmark between the card edge and the title, including
    // the padding inside its 44 pt touch target. The date uses the same columns.
    static func rowInsets(vertical: CGFloat) -> EdgeInsets {
        EdgeInsets(top: vertical, leading: spacing, bottom: vertical, trailing: spacing)
    }

    static let stepInsets = EdgeInsets(top: 4, leading: 10, bottom: 4, trailing: 16)
    static let stepSpacing: CGFloat = 6
    #else
    static let control: CGFloat = 22
    // A 16 pt checkbox has 3 pt of space on each side in its control column.
    // Keep the visible gap to both the card edge and the text at 12 pt.
    static let spacing: CGFloat = 9
    static let cardInset = spacing - 6  // The inset List already supplies 6 pt.
    static let stepSpacing = spacing
    #endif
}

// Both tasks and steps expose a real two-state control to keyboard and VoiceOver.
@ViewBuilder
func completionToggle(_ title: String, isOn: Binding<Bool>, selected: Bool = false) -> some View {
    #if os(macOS)
    Toggle(title, isOn: isOn)
        .toggleStyle(.checkbox)
        .labelsHidden()
        .frame(minWidth: TaskColumns.control)
        .help(title)
    #else
    Toggle(isOn: isOn) {
        Label(title, systemImage: isOn.wrappedValue ? "checkmark.circle.fill" : "circle")
            .frame(minWidth: TaskColumns.control, minHeight: 44)
            .contentShape(Rectangle())
    }
    .toggleStyle(.button)
    .labelStyle(.iconOnly)
    .buttonStyle(.plain)
    .font(.title3)
    .foregroundStyle(taskControlStyle(selected: selected, color: .accentColor))
    #endif
}

#if os(iOS)
// Follow the list's foreground as iPad selection changes between active blue
// and inactive gray. A fixed light or dark tint only works on one background.
private func taskControlStyle(selected: Bool, color: Color) -> AnyShapeStyle {
    selected ? AnyShapeStyle(HierarchicalShapeStyle.primary) : AnyShapeStyle(color)
}
#endif

struct TaskRow: View {
    @EnvironmentObject private var store: Library
    @Environment(\.dynamicTypeSize) private var typeSize
    let task: Item
    let scope: Scope
    let selected: Bool
    let open: () -> Void

    private var today: String { store.today }
    private var isToday: Bool { task.inDay(today) }

    var body: some View {
        Group {
            if typeSize.isAccessibilitySize {
                VStack(alignment: .leading, spacing: 4) {
                    summary
                    HStack {
                        completion
                        Spacer()
                        importance
                    }
                }
            } else {
                HStack(spacing: TaskColumns.spacing) {
                    completion
                    summary
                    importance
                }
            }
        }
        .contextMenu {
            Button(action: open) { Label(String(localized: "Edit Task"), systemImage: "pencil") }
            dayAction
            Menu {
                moveButton("inbox")
                ForEach(store.data.activeLists) { list in moveButton(list.id) }
            } label: { Label(String(localized: "Move to List"), systemImage: "folder") }
            deleteAction
        }
        .swipeActions(edge: .leading) { dayAction.tint(.orange) }
        .swipeActions { deleteAction }
    }

    private var completion: some View {
        completionToggle(task.done ? String(localized: "Mark as incomplete") : String(localized: "Mark as completed"),
                         isOn: Binding(get: { task.done }, set: { store.apply(task, ["done": .flag($0)]) }),
                         selected: selected)
            .accessibilityIdentifier("toggle-" + task.title)
    }

    private var summary: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(task.title)
                #if os(macOS)
                .font(.system(size: 14, weight: task.done ? .regular : .medium))
                #endif
                .strikethrough(task.done)
                .foregroundStyle(task.done && !selected ? .secondary : .primary)
                .lineLimit(typeSize.isAccessibilitySize ? nil : 3)
                .accessibilityIdentifier("open-" + task.title)
            metadata
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var importance: some View {
        Toggle(isOn: Binding(get: { task.star }, set: { store.apply(task, ["star": .flag($0)]) })) {
            Label(task.star ? String(localized: "Remove importance") : String(localized: "Mark as important"), systemImage: task.star ? "star.fill" : "star")
                #if os(iOS)
                .frame(minWidth: TaskColumns.control, minHeight: 44)
                .contentShape(Rectangle())
                #endif
        }
        .toggleStyle(.button)
        .labelStyle(.iconOnly)
        #if os(iOS)
        .buttonStyle(.plain)
        .foregroundStyle(taskControlStyle(selected: selected, color: task.star ? .orange : .secondary))
        #else
        .buttonStyle(.borderless)
        .font(.system(size: 15))
        .frame(width: TaskColumns.control, height: 26)
        .tint(task.star ? Color.orange : .secondary)
        #endif
        .help(task.star ? String(localized: "Remove importance") : String(localized: "Mark as important"))
        .accessibilityIdentifier("star-" + task.title)
    }

    private var metadata: some View {
        let steps = task.steps
        return TaskMetadataLine {
            if scope != .inbox && scope != .list(task.list) {
                Text(store.data.listName(task.list)).lineLimit(1).truncationMode(.tail).taskHint()
            }
            if scope != .today && isToday { Image(systemName: "sun.max").accessibilityLabel("My Day").taskHint() }
            if let due = task.due {
                let date = Dates.label(due, today: today)
                Label(date, systemImage: "calendar")
                    #if os(macOS)
                    .foregroundStyle(dueColor(due))
                    #else
                    .foregroundStyle(taskControlStyle(selected: selected, color: !task.done && due < today ? .red : .secondary))
                    #endif
                    .accessibilityLabel("Due date")
                    .accessibilityValue(Text(date))
                    .taskHint()
            }
            if let reminder = task.reminder {
                let time = reminderLabel(reminder)
                #if os(macOS)
                Label(time, systemImage: "bell")
                    .accessibilityLabel("Reminder time").accessibilityValue(Text(time)).taskHint()
                #else
                Image(systemName: "bell")
                    .accessibilityLabel("Reminder time").accessibilityValue(Text(time)).taskHint()
                #endif
            } else if task.fields["remind"]?.string != nil {
                Image(systemName: "bell").accessibilityLabel("Reminder time").taskHint()
            }
            if !steps.isEmpty {
                let progress = "\(steps.filter(\.value.done).count)/\(steps.count)"
                Label(progress, systemImage: "checklist").monospacedDigit()
                    .accessibilityLabel("Steps").accessibilityValue(Text(progress)).taskHint()
            }
            if !task.notes.isEmpty { Image(systemName: "note.text").accessibilityLabel("Notes").taskHint() }
            if !task.files.isEmpty { Image(systemName: "paperclip").accessibilityLabel("Attachments").taskHint() }
        }
        .labelStyle(MetadataLabelStyle())
        .foregroundStyle(selected ? .primary : .secondary)
    }

    #if os(macOS)
    private func dueColor(_ due: String) -> Color {
        // The active List selection can have the same accent as today's date.
        if selected { return .primary }
        guard !task.done else { return .secondary }
        if due < today { return .red }
        return due == today ? .accentColor : .secondary
    }
    #endif

    private func reminderLabel(_ date: Date) -> String {
        let day = Dates.day(date)
        let time = date.formatted(date: .omitted, time: .shortened)
        return day == task.due ? time : "\(Dates.label(day, today: today)) \(time)"
    }

    private var dayAction: some View {
        Button { store.apply(task, task.toggleDay(today)) } label: {
            Label(isToday ? String(localized: "Remove from My Day") : String(localized: "Include in My Day"), systemImage: isToday ? "sun.min" : "sun.max")
        }
    }

    private var deleteAction: some View {
        Button(role: .destructive) { store.apply(task, ["deleted": .flag(true)]) } label: {
            Label(String(localized: "Delete"), systemImage: "trash")
        }
    }

    private func moveButton(_ id: String) -> some View {
        Button(store.data.listName(id)) { store.apply(task, ["list": .text(id)]) }
            .disabled(task.list == id)
    }
}

extension View {
    // The divider occupies the preceding gap, outside the hint's measured bounds.
    // The layout clips it at the leading edge of each line, including in RTL.
    func taskHint() -> some View {
        overlay(alignment: .leading) {
            Text(verbatim: "・").fixedSize().accessibilityHidden(true)
                .frame(width: 0, alignment: .trailing)
        }
    }
}

// The default list label reserves a full row's icon column, even inside a caption.
private struct MetadataLabelStyle: LabelStyle {
    func makeBody(configuration: Configuration) -> some View {
        HStack(spacing: 4) {
            configuration.icon
            configuration.title
        }
    }
}

// Wrap whole labels instead of squeezing the due date and progress between icons.
struct TaskMetadataLine<Content: View>: View {
    private let content: Content
    #if os(macOS)
    @ScaledMetric(relativeTo: .subheadline) private var gap: CGFloat = 11
    #else
    @ScaledMetric(relativeTo: .caption) private var gap: CGFloat = 12
    #endif

    init(@ViewBuilder content: () -> Content) {
        self.content = content()
    }

    var body: some View {
        TaskMetadataLayout(gap: gap) { content }
            .clipped()
            .lineLimit(1)
            #if os(macOS)
            .font(.subheadline)
            #else
            .font(.caption)
            #endif
    }
}

private struct TaskMetadataLayout: Layout {
    let gap: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        layout(width: proposal.width, subviews: subviews).size
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let frames = layout(width: bounds.width, subviews: subviews).frames
        for (view, frame) in zip(subviews, frames) {
            view.place(at: CGPoint(x: bounds.minX + frame.minX, y: bounds.minY + frame.midY),
                       anchor: .leading, proposal: ProposedViewSize(width: frame.width, height: nil))
        }
    }

    private func layout(width: CGFloat?, subviews: Subviews) -> (size: CGSize, frames: [CGRect]) {
        let sizes = subviews.map { $0.sizeThatFits(ProposedViewSize(width: width, height: nil)) }
        let lineHeight = sizes.map(\.height).max() ?? 0
        var frames: [CGRect] = []
        var size = CGSize.zero
        var x: CGFloat = 0
        var y: CGFloat = 3
        for item in sizes {
            if let width, x > 0, x + item.width > width {
                x = 0
                y = size.height + 3
            }
            let frame = CGRect(x: x, y: y, width: item.width, height: lineHeight)
            frames.append(frame)
            size.width = max(size.width, frame.maxX)
            size.height = max(size.height, frame.maxY)
            x = frame.maxX + gap
        }
        return (size, frames)
    }
}
