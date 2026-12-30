import Foundation

struct SharedTaskDraft {
    let title: String
    let notes: String

    init(text: String, link: URL? = nil, suggestedName: String? = nil) {
        let candidates: [String?] = [text.trimmed, suggestedName?.trimmed, link?.host, link?.absoluteString]
        let source = candidates.compactMap { $0 }.first { !$0.isEmpty } ?? ""
        // Keep the share sheet's first-line preview, respecting the core's UTF-8
        // limit even for a single character made up of many Unicode scalars.
        var preview = ""
        var bytes = 0
        for character in source.prefix(120) {
            bytes += String(character).utf8.count
            guard !character.isNewline, bytes <= 4096 else { break }
            preview.append(character)
        }
        title = preview.trimmed
        var body = source == title ? "" : source
        if let link, !Self.containsLink(link, in: body) {
            let url = link.absoluteString
            body = body.isEmpty ? url : body + "\n" + url
        }
        notes = body
    }

    private static func containsLink(_ link: URL, in body: String) -> Bool {
        let url = link.absoluteString
        if body.split(whereSeparator: \.isWhitespace).contains(Substring(url)) { return true }
        // Captions can contain readable Unicode while the URL is percent-encoded.
        // Let Foundation find the boundaries, but ignore schemes it inferred for bare domains.
        guard let scheme = link.scheme, body.contains(scheme + ":") else { return false }
        guard let links = try? NSDataDetector(types: NSTextCheckingResult.CheckingType.link.rawValue) else { return false }
        let range = NSRange(body.startIndex..., in: body)
        return links.matches(in: body, range: range).contains { match in
            guard match.url?.absoluteString == url, let span = Range(match.range, in: body) else { return false }
            return body[span].hasPrefix(scheme + ":")
        }
    }
}

extension URL {
    var dayplifyTaskID: String? {
        guard scheme == "dayplify", host == "task",
              let id = UUID(uuidString: lastPathComponent) else { return nil }
        return id.uuidString.lowercased()
    }
}

extension Item {
    // Match the label and completion state displayed when the widget was rendered.
    var widgetVersion: String {
        [visitID?.uuidString ?? "", heads["title"] ?? "", heads["done"] ?? ""].joined(separator: ":")
    }
}

extension Core {
    @discardableResult
    func capture(title: String, list: String = "inbox", notes: String = "", today: Bool) async throws -> String {
        guard !title.trimmed.isEmpty else { throw DayplifyError(String(localized: "Enter a task name.")) }
        if list != "inbox" {
            let state = try await snapshot()
            guard state.activeLists.contains(where: { $0.id == list }) else {
                throw DayplifyError(String(localized: "This list was deleted. Choose another list."))
            }
        }
        var fields = Scope.list(list).newTask(title)
        if !notes.trimmed.isEmpty { fields["notes"] = .text(notes) }
        if today { fields["day"] = .text(Dates.day()) }
        return try await edit(nil, fields)
    }

    // A stale tap must not complete a renamed or reopened task.
    func completeToday(_ id: String, version: String) async throws {
        let state = try await snapshot()
        guard let item = state.activeTasks.first(where: { $0.id == id }),
              !item.done, item.inDay(Dates.day()), item.widgetVersion == version else { return }
        try await edit(item, ["done": .flag(true)])
    }
}
