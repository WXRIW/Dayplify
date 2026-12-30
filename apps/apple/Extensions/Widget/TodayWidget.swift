import AppIntents
import SwiftUI
import WidgetKit

private struct DayEntry: TimelineEntry {
    let date: Date
    var workspace = Workspaces.offline
    var items: [Item] = []
    var failed = false
}

private struct Provider: TimelineProvider {
    func placeholder(in context: Context) -> DayEntry { DayEntry(date: .now) }

    func getSnapshot(in context: Context, completion: @escaping (DayEntry) -> Void) {
        Task { completion(await read()) }
    }

    func getTimeline(in context: Context, completion: @escaping (Timeline<DayEntry>) -> Void) {
        Task {
            let entry = await read()
            let now = entry.date
            let midnight = Dates.calendar.dateInterval(of: .day, for: now)?.end ?? now.addingTimeInterval(3600)
            let next = min(midnight, now.addingTimeInterval(entry.failed ? 300 : 1800))
            completion(Timeline(entries: [entry], policy: .after(next)))
        }
    }

    private func read() async -> DayEntry {
        do {
            let spaces = try Workspaces.shared
            let core = try spaces.activeCore()
            let data = try await core.snapshot()
            guard let name = core.workspace, try spaces.isCurrent(core) else { return DayEntry(date: .now, failed: true) }
            let tasks = data.items(in: .today, today: Dates.day()).filter { !$0.done }
                .sorted { ($0.star ? 0 : 1, -$0.created) < ($1.star ? 0 : 1, -$1.created) }
            return DayEntry(date: .now, workspace: name, items: tasks)
        } catch { return DayEntry(date: .now, failed: true) }
    }
}

@available(iOS 17, *)
private struct CompleteTask: AppIntent {
    static var title: LocalizedStringResource = "Complete Task"
    static var isDiscoverable = false

    @Parameter(title: "Task") var identifier: String
    @Parameter(title: "Version") var version: String
    @Parameter(title: "Workspace") var workspace: String

    init() {}
    init(_ task: Item, workspace: String) {
        self.workspace = workspace
        identifier = task.id
        version = task.widgetVersion
    }

    func perform() async throws -> some IntentResult {
        defer { WidgetCenter.shared.reloadAllTimelines() }
        let spaces = try Workspaces.shared
        let core = try spaces.activeCore()
        if core.workspace == workspace {
            try await core.completeToday(identifier, version: version)
        }
        return .result()
    }
}

private struct TodayView: View {
    let entry: DayEntry
    @Environment(\.widgetFamily) private var family

    var body: some View {
        if #available(iOS 17, *) {
            content.containerBackground(.background, for: .widget)
        } else {
            content.padding()
        }
    }

    private var content: some View {
        let limit = family == .systemLarge ? 8 : 3
        return VStack(alignment: .leading, spacing: 8) {
            // Let the widest symbol set the column for every row at this text size.
            Grid(horizontalSpacing: 6, verticalSpacing: 8) {
                GridRow {
                    Image(systemName: "sun.max.fill").foregroundStyle(.orange)
                    Text(String(localized: "My Day"))
                        .foregroundStyle(.orange).lineLimit(1).minimumScaleFactor(0.8)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    Text("\(entry.items.count)").foregroundStyle(.secondary)
                        .monospacedDigit().fixedSize()
                }
                .font(.headline)
                ForEach(entry.items.prefix(limit)) { item in
                    GridRow {
                        if #available(iOS 17, *) {
                            Button(intent: CompleteTask(item, workspace: entry.workspace)) {
                                Label(String(localized: "Complete “\(item.title)”"), systemImage: "checkmark.circle")
                            }
                            .labelStyle(.iconOnly)
                            .buttonStyle(.borderless)
                        } else {
                            Image(systemName: "circle").foregroundStyle(.secondary)
                        }
                        Link(item.title, destination: URL(string: "dayplify://task/" + item.id + "?workspace=" + entry.workspace)!)
                            .lineLimit(1).font(.subheadline)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        if item.star { Image(systemName: "star.fill").foregroundStyle(.orange).font(.caption) }
                    }
                }
            }
            if entry.items.isEmpty {
                Text(entry.failed ? String(localized: "Open Dayplify to reload your tasks.") : String(localized: "No tasks for today"))
                    .font(.subheadline).foregroundStyle(.secondary)
            }
            Spacer(minLength: 0)
        }
        .privacySensitive()
        .widgetURL(URL(string: "dayplify://today"))
    }
}

@main
struct TodayWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "DayplifyToday", provider: Provider()) { entry in TodayView(entry: entry) }
            .configurationDisplayName(String(localized: "My Day"))
            .description(String(localized: "See your tasks for today."))
            .supportedFamilies([.systemSmall, .systemMedium, .systemLarge])
    }
}
