import AppKit
import SwiftUI
import XCTest
@testable import Dayplify

@MainActor
final class DesktopTests: XCTestCase {
    func testTaskDividersOnlyPaintBetweenHintsOnTheSameLine() throws {
        // Transparent stand-ins leave only the separator visible in the bitmap.
        func hasInk(width: CGFloat) throws -> Bool {
            let line = TaskMetadataLine {
                Color.clear.frame(width: 30, height: 22).taskHint()
                Color.clear.frame(width: 30, height: 22).taskHint()
            }.frame(width: width).foregroundStyle(.black).background(.white)
            let renderer = ImageRenderer(content: line)
            renderer.scale = 2
            let image = try XCTUnwrap(renderer.cgImage)
            let context = try XCTUnwrap(CGContext(data: nil, width: image.width, height: image.height,
                bitsPerComponent: 8, bytesPerRow: image.width, space: CGColorSpaceCreateDeviceGray(),
                bitmapInfo: CGImageAlphaInfo.none.rawValue))
            context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
            let bytes = UnsafeRawBufferPointer(start: context.data, count: image.width * image.height)
            return bytes.contains { $0 < 220 }
        }
        XCTAssertTrue(try hasInk(width: 100))
        XCTAssertFalse(try hasInk(width: 40))
    }

    func testSyncStatusRequiresSuccessfulSyncAndPrioritizesWaitingChanges() {
        var snapshot = Snapshot()
        XCTAssertEqual(snapshot.syncStatus(lastSync: nil), String(localized: "Waiting to sync"))
        XCTAssertEqual(snapshot.syncStatus(lastSync: .now), String(localized: "Synced"))
        snapshot.pending = 4
        XCTAssertEqual(snapshot.syncStatus(lastSync: nil), String(localized: "Pending changes: \(4.formatted())"))
        snapshot.waiting = 2
        XCTAssertEqual(snapshot.syncStatus(lastSync: .now), String(localized: "Waiting for recovery: \(2.formatted())"))
    }

    func testImportCompletionIncludesOnlyApplicableCounts() {
        func message(lists: Int, tasks: Int, backfilled: Int?) -> String {
            ImportReport.Summary(lists: lists, tasks: tasks, completed: 0, steps: 0, attachments: 0,
                                 skipped: 0, backfilled: backfilled, warnings: [:]).completionMessage
        }
        let added = String(localized: "Lists imported: \(1.formatted())\nTasks imported: \(0.formatted())")
        let saved = String(localized: "Source records added: \(3.formatted())")
        XCTAssertEqual(message(lists: 1, tasks: 0, backfilled: nil), added)
        XCTAssertEqual(message(lists: 1, tasks: 0, backfilled: 0), added)
        XCTAssertEqual(message(lists: 0, tasks: 0, backfilled: 3), saved)
        XCTAssertEqual(message(lists: 1, tasks: 0, backfilled: 3), added + "\n" + saved)
    }

    func testMicrosoftResultIsDismissibleWithoutAWindow() throws {
        XCTAssertNotNil(NSImage(named: "DayplifyMark"))
        let flow = TodoImport()
        flow.signIn(Library.shared)
        let result = try XCTUnwrap(flow.signInResult)
        XCTAssertEqual(result.title, String(localized: "Sign-in incomplete"))
        XCTAssertEqual(result.actionTitle, String(localized: "Sign In Again"))
        XCTAssertFalse(flow.active)
        flow.cancel()
        XCTAssertNil(flow.signInResult)
    }

    func testMicrosoftCallbackAndExclusiveImportAcrossWindows() async throws {
        let types = try XCTUnwrap(Bundle.main.object(forInfoDictionaryKey: "CFBundleURLTypes") as? [[String: Any]])
        let schemes = types.flatMap { $0["CFBundleURLSchemes"] as? [String] ?? [] }
        XCTAssertTrue(schemes.contains("msauth.com.wxriw.dayplify"))
        let callback = try XCTUnwrap(URL(string: "msauth.com.wxriw.dayplify://auth?code=test"))
        XCTAssertTrue(MicrosoftAuthorization.accepts(callback))
        let library = Library.shared
        guard library.testing else { throw DayplifyError("测试需要隔离的临时资料库。") }
        await library.activate()
        let first = TodoImport()
        let second = TodoImport()
        defer { first.cancel(); second.cancel() }
        let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: file) }
        try Data(#"{"value":[{"id":"sample","displayName":"Sample","tasks":[]}]}"#.utf8).write(to: file)
        first.previewFile(file, in: library)
        XCTAssertTrue(library.importing)
        second.previewFile(file, in: library)
        XCTAssertFalse(second.active)
        first.cancel()
        XCTAssertFalse(library.importing)
        second.previewFile(file, in: library)
        for _ in 0..<100 {
            if case .preview = second.phase { break }
            try await Task.sleep(for: .milliseconds(50))
        }
        guard case .preview(let report) = second.phase else { return XCTFail("No import preview") }
        XCTAssertEqual(report.summary.lists, 1)
        XCTAssertTrue(library.importing)
        XCTAssertNil(first.error)
        XCTAssertFalse(first.active)
        second.cancel()
        XCTAssertFalse(library.importing)
        XCTAssertFalse(library.data.lists.contains { $0.title == "Sample" })
    }

    func testLanguageResources() throws {
        for (locale, title, add) in [("en", "My Day", "Add a task"), ("zh-Hans", "我的一天", "添加任务")] {
            let folder = try XCTUnwrap(Bundle.main.url(forResource: locale, withExtension: "lproj"))
            let bundle = try XCTUnwrap(Bundle(url: folder))
            XCTAssertEqual(bundle.localizedString(forKey: "My Day", value: "missing", table: nil), title)
            XCTAssertEqual(bundle.localizedString(forKey: "Add a task", value: "missing", table: nil), add)
            XCTAssertEqual(bundle.localizedString(forKey: "Offline workspace", value: "missing", table: nil),
                           locale == "en" ? "Local workspace" : "本机空间")
        }
        let chinese = Bundle.main.preferredLocalizations.first?.hasPrefix("zh") == true
        XCTAssertEqual(Scope.today.title(in: Library.shared.data), chinese ? "我的一天" : "My Day")
    }

    func testInspectorFitsBesideTaskList() {
        // A collapsed sidebar can leave more space than an expanded one in a wider window.
        XCTAssertFalse(MacLayout.fitsInspector(in: 660 - 204))
        XCTAssertFalse(MacLayout.fitsInspector(in: 960 - 320))
        XCTAssertTrue(MacLayout.fitsInspector(in: 960))
        XCTAssertTrue(MacLayout.fitsInspector(in: 1060 - 240))
    }

    func testDesktopWindowEditorAndPanel() async throws {
        let library = Library.shared
        guard library.testing else { throw DayplifyError("测试需要隔离的临时资料库。") }
        await library.activate()
        XCTAssertTrue(library.ready)
        for title in ["📚 阅读", "🎮游戏", "工作", "👩🏽‍💻 开发", "🇨🇳 旅行", "✅"] {
            let list = try await library.edit(nil, ["title": .text(title)], kind: .list)
            let item = try XCTUnwrap(Scope.list(list).customList(in: library.data))
            XCTAssertEqual(item.title, title)
            if title == "工作" {
                XCTAssertNil(item.list_icon)
            } else {
                XCTAssertEqual(item.list_icon?.emoji, String(title.prefix(1)))
                XCTAssertEqual(item.list_icon?.label, String(title.dropFirst()).trimmed)
            }
        }
        let id = try await library.edit(nil, Scope.today.newTask("周五前提交报销"))
        try await library.edit(nil, Scope.today.newTask("给阳台上的薄荷浇水"))
        try await library.edit(nil, Scope.today.newTask("整理读书会笔记"))
        let task = try XCTUnwrap(library.data.tasks.first { $0.id == id })
        try await library.edit(task, ["star": .flag(true), "due": .text(library.today),
            "remind": .text(Date.now.addingTimeInterval(7200).ISO8601Format()), "notes": .text("保留发票"),
            "step:" + UUID().uuidString: .step(Step(title: "核对发票"))])
        let receipt = try XCTUnwrap(library.core.root).appendingPathComponent("invoice.txt")
        try Data("Invoice".utf8).write(to: receipt)
        try await library.core.attach(to: task, url: receipt)
        let attached = try await library.core.snapshot()
        let file = try XCTUnwrap(attached.tasks.first { $0.id == id }?.files.first?.value)
        let cached = try XCTUnwrap(library.core.root).appendingPathComponent("files/" + file.hash)
        try FileManager.default.removeItem(at: cached)
        await library.reload()
        XCTAssertFalse(library.data.cached.contains(file.hash))
        // A backup can restore a local file before the next library refresh.
        try FileManager.default.copyItem(at: receipt, to: cached)
        let exported = try await library.fileData(file)
        XCTAssertEqual(exported, Data("Invoice".utf8))
        XCTAssertTrue(library.data.cached.contains(file.hash))
        let plant = try XCTUnwrap(library.data.tasks.first { $0.title.contains("薄荷") })
        try await library.edit(plant, ["done": .flag(true)])
        try await Task.sleep(for: .milliseconds(650))
        let window = try XCTUnwrap(NSApp.windows.first { $0.isVisible && $0.canBecomeMain && $0.frame.width >= 650 })
        NSApp.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
        window.setContentSize(NSSize(width: 1060, height: 660))
        try await Task.sleep(for: .milliseconds(350))
        library.openTask = id
        let content = try XCTUnwrap(window.contentView)
        // Inspector presentation can outlast a fixed delay on a busy test machine.
        var previous: NSRect?
        var presented = false
        for _ in 0..<32 {
            try await Task.sleep(for: .milliseconds(250))
            let frame = titleField(task.title, in: content).map { $0.convert($0.bounds, to: content) }
            if let frame, content.bounds.contains(frame), !frame.isEmpty, frame == previous {
                presented = true
                break
            }
            previous = frame
        }
        XCTAssertNil(library.openTask)
        XCTAssertTrue(presented, "任务详情应在窗口内显示当前任务的标题输入框")
        let toggleSidebar = #selector(NSSplitViewController.toggleSidebar(_:))
        if #available(macOS 14, *) {
            XCTAssertTrue(window.firstResponder?.tryToPerform(toggleSidebar, with: nil) == true)
            try await Task.sleep(for: .milliseconds(600))
            let inspector = try XCTUnwrap(titleField(task.title, in: content))
            let search = try XCTUnwrap(window.toolbar?.items.compactMap { item in
                item.view.flatMap { searchField(in: $0) }
            }.first)
            XCTAssertLessThan(search.convert(search.bounds, to: nil).maxX,
                              inspector.convert(inspector.bounds, to: nil).minX)
            XCTAssertTrue(window.makeFirstResponder(search))
            let input = try XCTUnwrap(search.currentEditor() as? NSTextView)
            input.insertText("报销", replacementRange: NSRange(location: 0, length: 0))
            try await Task.sleep(for: .milliseconds(350))
            XCTAssertTrue(window.firstResponder?.tryToPerform(toggleSidebar, with: nil) == true)
            try await Task.sleep(for: .milliseconds(600))
            let restored = try XCTUnwrap(searchField(in: content))
            XCTAssertEqual(restored.stringValue, "报销")
            XCTAssertTrue(window.makeFirstResponder(restored))
            let restoredInput = try XCTUnwrap(restored.currentEditor() as? NSTextView)
            restoredInput.insertText("", replacementRange: NSRange(location: 0, length: restoredInput.string.utf16.count))
            try await Task.sleep(for: .milliseconds(350))
        }
        let title = try XCTUnwrap(titleField(task.title, in: content))
        XCTAssertTrue(window.makeFirstResponder(title))
        let editor = try XCTUnwrap(title.currentEditor() as? NSTextView)
        let revised = task.title + "单"
        editor.insertText(revised, replacementRange: NSRange(location: 0, length: editor.string.utf16.count))
        try await Task.sleep(for: .milliseconds(400))
        let shortcut = try XCTUnwrap(NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: .command, timestamp: 0,
            windowNumber: window.windowNumber, context: nil, characters: "s",
            charactersIgnoringModifiers: "s", isARepeat: false, keyCode: 1))
        XCTAssertTrue(window.performKeyEquivalent(with: shortcut))
        for _ in 0..<40 {
            if library.data.activeTasks.contains(where: { $0.id == id && $0.title == revised }) { break }
            try await Task.sleep(for: .milliseconds(50))
        }
        XCTAssertEqual(library.data.activeTasks.first { $0.id == id }?.title, revised)
        let panel = QuickPanel.shared
        panel.show()
        try await Task.sleep(for: .milliseconds(450))
        XCTAssertTrue(panel.isVisible)
        XCTAssertEqual(panel.title, String(localized: "Add to My Day"))
        XCTAssertTrue(panel.styleMask.contains([.titled, .closable, .nonactivatingPanel]))
        XCTAssertNotNil(panel.standardWindowButton(.closeButton))
        panel.cancelOperation(nil)
        XCTAssertFalse(panel.isVisible)
        panel.show()
        panel.performClose(nil)
        XCTAssertFalse(panel.isVisible)
        let data = try await Core(root: library.core.root).snapshot()
        XCTAssertEqual(data.activeTasks.count, 3)
        XCTAssertEqual(data.activeTasks.first { $0.id == id }?.steps.first?.value.title, "核对发票")
        XCTAssertEqual(data.activeTasks.filter(\.done).count, 1)

        // At the minimum width the same editor uses the sheet's native footer.
        window.setContentSize(NSSize(width: 660, height: 480))
        try await Task.sleep(for: .milliseconds(400))
        library.openTask = id
        for _ in 0..<40 where window.attachedSheet == nil {
            try await Task.sleep(for: .milliseconds(100))
        }
        let sheet = try XCTUnwrap(window.attachedSheet)
        try await Task.sleep(for: .milliseconds(400))
        XCTAssertNotNil(titleField(revised, in: try XCTUnwrap(sheet.contentView)))
    }

    func testNarrowDraftWithDate() async throws {
        let library = Library.shared
        guard library.testing else { throw DayplifyError("测试需要隔离的临时资料库。") }
        await library.activate()
        var draft = QuickDraft()
        draft.title = "Check train connections"
        draft.due = "2031-12-28"
        let view = TasksView(scope: .planned, visitID: library.core.visitID,
                            query: .constant(""), quick: .constant(draft), selection: nil,
                            open: { _ in }, settings: {}, rename: { _ in },
                            moveList: { _, _ in }, remove: { _ in })
            .environmentObject(library)
            .frame(width: MacLayout.taskMinimum, height: 410)
        let window = NSWindow(contentViewController: NSHostingController(rootView: view))
        window.isReleasedWhenClosed = false
        defer { window.close() }
        window.makeKeyAndOrderFront(nil)
        try await Task.sleep(for: .milliseconds(450))
        let content = try XCTUnwrap(window.contentView)
        let field = try XCTUnwrap(titleField(draft.title, in: content))
        XCTAssertGreaterThanOrEqual(field.bounds.width, 80)
        XCTAssertTrue(content.bounds.contains(field.convert(field.bounds, to: content)))
    }

    func testQuickDraftDistinguishesRetypedTitlesAndReselectedDates() {
        var draft = QuickDraft()
        draft.title = "Report"
        draft.due = "2031-01-01"
        let submitted = draft
        draft.title = "Report"
        XCTAssertEqual(draft, submitted)
        draft.title = ""
        draft.title = "Report"
        XCTAssertNotEqual(draft, submitted)
        draft = submitted
        draft.due = nil
        draft.due = "2031-01-01"
        XCTAssertNotEqual(draft, submitted)

        draft.title = "神"
        let pending = draft
        draft.title = "\u{FA19}"
        XCTAssertNotEqual(draft, pending)
    }

    func testScheduleRefreshWhileEditingNotes() async throws {
        let library = Library.shared
        guard library.testing else { throw DayplifyError("测试需要隔离的临时资料库。") }
        await library.activate()
        let id = try await library.edit(nil, Scope.inbox.newTask("Check schedule"))
        let item = try XCTUnwrap(library.data.activeTasks.first { $0.id == id })
        var draft = TaskDraft(item)
        draft.notes = "Unsaved"
        let view = TaskEditor(draft: Binding(get: { draft }, set: { draft = $0 }),
                              visitID: item.visitID, inInspector: false, cancel: {}, saved: {}).environmentObject(library)
        let window = NSWindow(contentViewController: NSHostingController(rootView: view))
        window.isReleasedWhenClosed = false
        defer { window.close() }
        window.makeKeyAndOrderFront(nil)
        try await Task.sleep(for: .milliseconds(200))
        try await library.edit(item, ["due": .text(library.today), "remind": .text("2031-01-01T09:00:34Z")])
        for _ in 0..<40 where draft.due == nil { try await Task.sleep(for: .milliseconds(50)) }
        let current = try XCTUnwrap(library.data.activeTasks.first { $0.id == id })
        XCTAssertTrue(draft.inDay(library.today, current: current))
        XCTAssertEqual(draft.due, library.today)
        XCTAssertEqual(draft.reminder, current.reminder)
        XCTAssertEqual(draft.changes, ["notes": .text("Unsaved")])
        draft.due = nil
        try await library.edit(draft.original, draft.changes)
        let updated = try XCTUnwrap(library.data.activeTasks.first { $0.id == id })
        XCTAssertNil(updated.due)
        XCTAssertEqual(updated.notes, "Unsaved")
        try await library.edit(updated, ["deleted": .flag(true)])
    }

    private func searchField(in view: NSView) -> NSSearchField? {
        if let field = view as? NSSearchField { return field }
        for child in view.subviews {
            if let field = searchField(in: child) { return field }
        }
        return nil
    }

    private func titleField(_ text: String, in view: NSView) -> NSTextField? {
        guard !view.isHidden else { return nil }
        if let field = view as? NSTextField, field.isEditable, field.stringValue == text { return field }
        for child in view.subviews {
            if let field = titleField(text, in: child) { return field }
        }
        return nil
    }
}
