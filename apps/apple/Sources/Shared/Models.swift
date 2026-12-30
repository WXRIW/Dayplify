import Foundation

extension String {
    var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }

    // Swift string equality can hide edits to compatibility ideographs or
    // combining marks. The store preserves the exact UTF-8 spelling.
    func editedTitle(from original: String) -> String? {
        guard !utf8.elementsEqual(original.utf8) else { return nil }
        let value = trimmed
        return value.utf8.elementsEqual(original.utf8) ? nil : value
    }
}

// Due dates are civil days. A reminder, unlike a due date, represents an instant.
enum Dates {
    static var calendar: Calendar {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .current
        return calendar
    }

    // A zone can skip a whole calendar day when its UTC offset changes.
    // Use today's offset for date-only controls so they also highlight local today.
    static func dueCalendar(in zone: TimeZone = .current) -> Calendar {
        var result = Calendar(identifier: .gregorian)
        result.timeZone = TimeZone(secondsFromGMT: zone.secondsFromGMT()) ?? zone
        return result
    }

    static func day(_ date: Date = .now, in calendar: Calendar = Dates.calendar) -> String {
        let c = calendar.dateComponents([.year, .month, .day], from: date)
        return String(format: "%04d-%02d-%02d", c.year!, c.month!, c.day!)
    }

    static func date(_ day: String, in calendar: Calendar) -> Date? {
        let parts = day.split(separator: "-").compactMap { Int($0) }
        guard parts.count == 3 else { return nil }
        let components = DateComponents(year: parts[0], month: parts[1], day: parts[2], hour: 12)
        // Foundation can move a valid stored day forward across the Gregorian cutover.
        guard let date = calendar.date(from: components), Self.day(date, in: calendar) == day else { return nil }
        return date
    }

    static func instant(_ value: String) -> Date? {
        // Older Foundation versions treat .time(...) as a time-only format.
        // Parse the entire date, including the offset on imported reminders.
        let format = Date.ISO8601FormatStyle(includingFractionalSeconds: value.contains("."))
        return try? Date(value, strategy: format)
    }

    static func label(_ day: String, today: String, in calendar: Calendar = dueCalendar()) -> String {
        if day == today { return String(localized: "Today") }
        guard let date = date(day, in: calendar) else { return day }
        if calendar.isDateInTomorrow(date) { return String(localized: "Tomorrow") }
        if calendar.isDateInYesterday(date) { return String(localized: "Yesterday") }
        var style = day.prefix(4) == today.prefix(4) ? Date.FormatStyle().month().day() :
            Date.FormatStyle(date: .abbreviated, time: .omitted)
        style.timeZone = calendar.timeZone
        return date.formatted(style)
    }
}

struct Step: Codable, Equatable, Sendable {
    var title: String
    var done = false
    var created: Int64? = Int64(Date().timeIntervalSince1970 * 1000)
}

struct Attachment: Codable, Equatable, Sendable {
    let name: String
    let hash: String
    let size: Int64
}

enum Value: Codable, Equatable, Sendable {
    case text(String), flag(Bool), step(Step), file(Attachment), null

    init(from decoder: Decoder) throws {
        let value = try decoder.singleValueContainer()
        if value.decodeNil() { self = .null }
        else if let s = try? value.decode(String.self) { self = .text(s) }
        else if let b = try? value.decode(Bool.self) { self = .flag(b) }
        else if let step = try? value.decode(Step.self) { self = .step(step) }
        else { self = .file(try value.decode(Attachment.self)) }
    }

    func encode(to encoder: Encoder) throws {
        var value = encoder.singleValueContainer()
        switch self {
        case let .text(s): try value.encode(s)
        case let .flag(b): try value.encode(b)
        case let .step(s): try value.encode(s)
        case let .file(f): try value.encode(f)
        case .null: try value.encodeNil()
        }
    }

    var string: String? {
        if case let .text(s) = self { return s }
        return nil
    }
}

typealias Changes = [String: Value]

enum ItemKind: String, Sendable {
    case task, list, group
}

struct ListIcon: Decodable, Equatable, Sendable {
    let emoji: String
    let label: String
}

struct Item: Decodable, Identifiable, Equatable, Sendable {
    struct Conflict: Decodable, Equatable, Sendable {
        let field: String
        let value: Value
    }

    let id: String
    let created: Int64
    let completed_at: Int64?
    let deleted_at: Int64?
    let list_icon: ListIcon?
    fileprivate(set) var fields: Changes
    fileprivate(set) var heads: [String: String]
    // Local to one visit. Independent imports may have identical record IDs
    // and heads, even when they belong to different accounts.
    fileprivate(set) var visitID: UUID?
    let conflicts: [Conflict]

    var title: String { fields["title"]?.string ?? "" }
    var notes: String { fields["notes"]?.string ?? "" }
    var list: String { fields["list"]?.string ?? "inbox" }
    var group: String? { fields["group"]?.string }
    var due: String? { fields["due"]?.string }
    var reminder: Date? { fields["remind"]?.string.flatMap(Dates.instant) }
    var done: Bool { fields["done"] == .flag(true) }
    var star: Bool { fields["star"] == .flag(true) }
    var deleted: Bool { fields["deleted"] == .flag(true) }

    func dragToken(_ kind: ItemKind) -> String {
        let parent = kind == .list ? "group" : "list"
        return ["dayplify-" + kind.rawValue, visitID?.uuidString ?? "", id, heads[parent] ?? ""]
            .joined(separator: ":")
    }

    func inDay(_ day: String) -> Bool {
        inDay(day, due: due)
    }

    fileprivate func inDay(_ day: String, due: String?) -> Bool {
        fields["day"]?.string == day || (due == day && fields["excluded_day"]?.string != day)
    }

    static func dayChange(_ today: String, included: Bool) -> Changes {
        included ? ["day": .text(today), "excluded_day": .null] :
            ["day": .null, "excluded_day": .text(today)]
    }

    func toggleDay(_ today: String) -> Changes {
        Self.dayChange(today, included: !inDay(today))
    }

    var steps: [(key: String, value: Step)] {
        fields.compactMap { key, value -> (key: String, value: Step)? in
            if case let .step(step) = value { return (key, step) }
            return nil
        }.sorted { ($0.value.created ?? 0, $0.key) < ($1.value.created ?? 0, $1.key) }
    }

    var files: [(key: String, value: Attachment)] {
        fields.compactMap { key, value -> (key: String, value: Attachment)? in
            if case let .file(file) = value { return (key, file) }
            return nil
        }.sorted { ($0.value.name, $0.key) < ($1.value.name, $1.key) }
    }

    func contains(_ query: String) -> Bool {
        title.localizedStandardContains(query) || notes.localizedStandardContains(query) ||
            steps.contains { $0.value.title.localizedStandardContains(query) } ||
            files.contains { $0.value.name.localizedStandardContains(query) }
    }

    func recentlyDeleted(at now: Date = .now) -> Bool {
        guard let deleted_at else { return false }
        return Double(deleted_at) / 1000 > now.timeIntervalSince1970 - 30 * 86400
    }
}

enum Scope: Hashable, Identifiable, Sendable {
    case today, important, planned, all, completed, trash, inbox, list(String)

    static let smart: [Scope] = [.today, .important, .planned, .all, .completed]
    var id: Self { self }
    var listID: String {
        if case let .list(id) = self { return id }
        return "inbox"
    }
    var canAdd: Bool { self != .completed && self != .trash }

    func matches(_ task: Item, today: String) -> Bool {
        switch self {
        case .today: return task.inDay(today)
        case .important: return task.star
        case .planned: return task.due != nil || task.fields["remind"]?.string != nil
        case .all: return true
        case .completed: return task.done
        case .trash: return task.recentlyDeleted()
        case .inbox, .list: return task.list == listID
        }
    }

    func newTask(_ title: String, due: String? = nil, today: String = Dates.day()) -> Changes {
        var fields: Changes = ["title": .text(title.trimmed), "list": .text(listID)]
        if self == .today { fields["day"] = .text(today) }
        if self == .important { fields["star"] = .flag(true) }
        if let due { fields["due"] = .text(due) }
        else if self == .planned { fields["due"] = .text(today) }
        return fields
    }
}

struct Snapshot: Decodable, Equatable, Sendable {
    var tasks: [Item] = []
    var lists: [Item] = []
    var groups: [Item] = []
    var cached: Set<String> = []
    var pending = 0
    var waiting = 0
    var server: String?
    var instance: String?

    mutating func assign(to visitID: UUID) {
        for index in tasks.indices { tasks[index].visitID = visitID }
        for index in lists.indices { lists[index].visitID = visitID }
        for index in groups.indices { groups[index].visitID = visitID }
    }

    var activeLists: [Item] { lists.filter { !$0.deleted }.sorted { $0.created < $1.created } }
    var activeGroups: [Item] { groups.filter { !$0.deleted }.sorted { $0.created < $1.created } }
    var listHierarchy: (groups: [Item], members: [String?: [Item]]) {
        let visible = activeGroups
        let ids = Set(visible.map(\.id))
        // A group can be removed or arrive after its lists during sync.
        let members = Dictionary(grouping: activeLists) { list -> String? in
            guard let id = list.group, ids.contains(id) else { return nil }
            return id
        }
        return (visible, members)
    }
    var activeTasks: [Item] {
        let removed = Set(lists.lazy.filter(\.deleted).map(\.id))
        return tasks.filter { !$0.deleted && !removed.contains($0.list) }
    }
    // A sync page can include a task before its list arrives. Group it with
    // Tasks for display only, preserving the original list in editor drafts.
    private var knownLists: Set<String> { Set(lists.map(\.id)) }
    var openCounts: [String: Int] {
        let known = knownLists
        var counts: [String: Int] = [:]
        for task in activeTasks where !task.done {
            counts[known.contains(task.list) ? task.list : "inbox", default: 0] += 1
        }
        return counts
    }
    func listName(_ id: String) -> String {
        lists.first { $0.id == id }?.title ?? String(localized: "Tasks")
    }
    func items(in scope: Scope, today: String, search: String = "") -> [Item] {
        let query = search.trimmed
        if !query.isEmpty { return activeTasks.filter { $0.contains(query) } }
        if scope == .trash { return tasks.filter { $0.recentlyDeleted() } }
        if scope == .inbox {
            let known = knownLists
            return activeTasks.filter { !known.contains($0.list) }
        }
        return activeTasks.filter { scope.matches($0, today: today) }
    }

    func reminderQueue(at now: Date) -> (events: ArraySlice<(Item, Date)>, refillAt: Date?) {
        let upcoming = activeTasks.compactMap { task -> (Item, Date)? in
            guard !task.done, let date = task.reminder, date > now else { return nil }
            return (task, date)
        }.sorted { ($0.1, $0.0.id) < ($1.1, $1.0.id) }
        let events = upcoming.prefix(60)
        // A foreground refresh can free a slot even when the database hasn't changed.
        return (events, upcoming.count > events.count ? events.first?.1 : nil)
    }
}

struct TaskDraft: Identifiable, Equatable {
    private(set) var original: Item
    var id: String { original.id }
    var title: String
    var notes: String
    var list: String
    var due: String?
    var reminder: Date? {
        didSet {
            // The picker only exposes minutes. Returning to the imported minute
            // must preserve its seconds and leave the original timestamp untouched.
            guard let reminder, let minute = Dates.calendar.dateInterval(of: .minute, for: reminder) else { return }
            if let saved = original.reminder, saved >= minute.start && saved < minute.end {
                self.reminder = saved
            } else {
                self.reminder = minute.start
            }
        }
    }
    private(set) var newStepRevision: UUID?
    var newStep = "" {
        didSet { if !newStep.utf8.elementsEqual(oldValue.utf8) { newStepRevision = UUID() } }
    }
    var renamingStep: String?
    var stepTitle = ""

    mutating func finishAddingStep(_ revision: UUID?) {
        if newStepRevision == revision { newStep = "" }
    }

    init(_ item: Item) {
        original = item
        title = item.title
        notes = item.notes
        list = item.list
        due = item.due
        reminder = item.reminder
    }

    // The due date is saved on Done, but My Day choices take effect immediately.
    // Keep the latest date from another window unless this draft changes it.
    func inDay(_ today: String, current: Item) -> Bool {
        current.inDay(today, due: due == original.due ? current.due : due)
    }

    // Keep the schedule controls in sync with My Day while editing other fields.
    // Only advance the versions of fields this window hasn't edited.
    mutating func refreshSchedule(from item: Item) {
        guard item.id == id, item.visitID == original.visitID else { return }
        if due == original.due {
            original.fields["due"] = item.fields["due"]
            original.heads["due"] = item.heads["due"]
            due = item.due
        }
        if reminder == original.reminder {
            original.fields["remind"] = item.fields["remind"]
            original.heads["remind"] = item.heads["remind"]
            reminder = item.reminder
        }
    }

    // A step can be added or toggled while there is an unsaved title or note.
    // Adopt only the step version the user just selected. Refreshing all heads
    // here would let the older draft overwrite another window's changes.
    mutating func beginRenaming(_ key: String, in item: Item) {
        guard item.id == id, item.visitID == original.visitID, case let .step(step) = item.fields[key] else { return }
        original.fields[key] = .step(step)
        original.heads[key] = item.heads[key]
        renamingStep = key
        stepTitle = step.title
    }

    mutating func cancelRename() {
        renamingStep = nil
        stepTitle = ""
    }

    // A deletion in another window removes the entire row, including its Cancel button.
    func renamedStepMissing(in item: Item) -> Bool {
        guard let key = renamingStep else { return false }
        if case .step = item.fields[key] { return false }
        return true
    }

    func canSave(in item: Item?) -> Bool {
        guard let item, item.id == id, item.visitID == original.visitID, !title.trimmed.isEmpty else { return false }
        return renamingStep == nil || (!stepTitle.trimmed.isEmpty && !renamedStepMissing(in: item))
    }

    // Send just the dirty fields. The core compares their heads against what this
    // window actually saw, even if another window or sync has already refreshed.
    var changes: Changes {
        var result: Changes = [:]
        // Imported titles may have surrounding spaces. Normalize only actual edits.
        if let value = title.editedTitle(from: original.title) { result["title"] = .text(value) }
        if !notes.utf8.elementsEqual(original.notes.utf8) { result["notes"] = .text(notes) }
        if list != original.list { result["list"] = .text(list) }
        if due != original.due { result["due"] = due.map(Value.text) ?? .null }
        if reminder != original.reminder {
            result["remind"] = reminder.map { .text($0.ISO8601Format()) } ?? .null
        }
        if let key = renamingStep, case var .step(step) = original.fields[key],
           let value = stepTitle.editedTitle(from: step.title), !value.isEmpty {
            step.title = value
            result[key] = .step(step)
        }
        return result
    }

    var isDirty: Bool { !changes.isEmpty || !newStep.trimmed.isEmpty }
}
