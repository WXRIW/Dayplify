import Foundation
import XCTest

final class CoreTests: XCTestCase {
    private var folder: URL!
    private var core: Core!

    override func setUpWithError() throws {
        folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: false)
        core = Core(root: folder)
    }

    override func tearDownWithError() throws {
        if let folder { try FileManager.default.removeItem(at: folder) }
    }

    func testSecurityPageUsesOnlyTheSyncServerAddress() {
        func page(_ base: String) -> String? {
            Login(url: base, token: "private-token", username: "example", account_id: UUID(),
                  profile: "profile").securityURL?.absoluteString
        }
        for base in ["https://sync.example.org/team%20one", "http://localhost", "http://127.0.0.1:45821", "http://[::1]:45821"] {
            XCTAssertEqual(page(base), base + "/account/")
            XCTAssertEqual(page(base + "/"), base + "/account/")
        }
        for invalid in ["http://sync.example.org", "http://localhost.example.org", "file:///tmp",
                        "https://user:pass@sync.example.org", "https://sync.example.org?token=value",
                        "https://sync.example.org#secret", "not a URL"] {
            XCTAssertNil(page(invalid))
        }
    }

    func testRestartStepsDatesAndSearch() async throws {
        let date = "2027-03-01"
        let list = try await core.edit(nil, ["title": .text("差旅")], kind: .list)
        var values = Scope.list(list).newTask("周五前报销", due: date)
        values["notes"] = .text("财务部\n#出差")
        values["remind"] = .text("2027-03-01T09:12:34.1234567+08:00")
        values["step:" + UUID().uuidString] = .step(Step(title: "核对发票"))
        let id = try await core.edit(nil, values)
        let reopened = try await Core(root: folder).snapshot()
        let item = try XCTUnwrap(reopened.items(in: .today, today: date).first)
        XCTAssertEqual(item.id, id)
        let second = try XCTUnwrap(Dates.instant("2027-03-01T01:12:34Z"))
        let reminder = try XCTUnwrap(item.reminder)
        XCTAssertEqual(reminder.timeIntervalSince(second), 0.1234567, accuracy: 0.000001)
        XCTAssertEqual(reopened.reminderQueue(at: second).events.first?.0.id, id)
        XCTAssertTrue(reopened.reminderQueue(at: second.addingTimeInterval(1)).events.isEmpty)
        XCTAssertEqual(reopened.items(in: .inbox, today: date, search: "发票").first?.id, id)
        XCTAssertEqual(reopened.items(in: .all, today: date, search: "#出差").count, 1)
        try await core.edit(item, item.toggleDay(date))
        let next = try await core.snapshot()
        XCTAssertEqual(next.tasks.first?.due, date)
        XCTAssertTrue(next.items(in: .today, today: date).isEmpty)
        XCTAssertEqual(next.pending, 3)
        XCTAssertEqual(next.listName(list), "差旅")
    }

    func testSkippedCivilDaysKeepTheirDueDateAndLabel() throws {
        for (name, key) in [("Pacific/Apia", "2011-12-30"), ("Pacific/Fakaofo", "2011-12-30"),
                            ("Pacific/Kiritimati", "1994-12-31"), ("America/Los_Angeles", "2024-11-03")] {
            let zone = try XCTUnwrap(TimeZone(identifier: name))
            let picker = Dates.dueCalendar(in: zone)
            let date = try XCTUnwrap(Dates.date(key, in: picker))
            XCTAssertEqual(Dates.day(date, in: picker), key, name)
            let noon = try XCTUnwrap(Dates.instant(key + "T12:00:00Z"))
            var format = Date.FormatStyle(date: .abbreviated, time: .omitted)
            format.timeZone = .gmt
            XCTAssertEqual(Dates.label(key, today: "2026-01-01", in: picker), noon.formatted(format), name)
            var local = Dates.calendar
            local.timeZone = zone
            let now = Date.now
            XCTAssertEqual(Dates.day(now, in: picker), Dates.day(now, in: local), name)
        }
    }

    func testDueDatesAcrossTheGregorianCutoverKeepTheirStoredDay() async throws {
        let calendar = Dates.dueCalendar(in: .gmt)
        for number in 4...15 {
            let day = String(format: "1582-10-%02d", number)
            if let date = Dates.date(day, in: calendar) {
                XCTAssertEqual(Dates.day(date, in: calendar), day)
            } else {
                XCTAssertTrue((5...14).contains(number))
                XCTAssertEqual(Dates.label(day, today: "2026-12-29", in: calendar), day)
            }
        }

        try await core.edit(nil, Scope.inbox.newTask("Archive", due: "1582-10-05"))
        let snapshot = try await core.snapshot()
        var draft = TaskDraft(try XCTUnwrap(snapshot.activeTasks.first))
        draft.notes = "Keep the original date"
        XCTAssertEqual(draft.changes, ["notes": .text(draft.notes)])
        try await core.edit(draft.original, draft.changes)
        let reopened = try await core.snapshot()
        XCTAssertEqual(reopened.activeTasks.first?.due, "1582-10-05")
    }

    func testStoredReminderFormatsReachTheQueueAfterRestart() async throws {
        let samples = [
            ("2031-01-02t03:04:05z", "2031-01-02T03:04:05Z"),
            ("2031-01-02 03:04:05Z", "2031-01-02T03:04:05Z"),
            ("2031-01-02T03:04:05.123456789012Z", "2031-01-02T03:04:05.123456789Z"),
            ("2029-03-01 09:12:34.1234567+08:00", "2029-03-01T01:12:34.1234567Z"),
            ("2029-03-01T09:12:34.1234567+08:00", "2029-03-01T01:12:34.1234567Z")
        ]
        var expected: [String: Date] = [:]
        for (raw, utc) in samples {
            let id = try await core.edit(nil, ["title": .text(raw), "remind": .text(raw)])
            expected[id] = try XCTUnwrap(Dates.instant(utc))
        }
        let reopened = try await Core(root: folder).snapshot()
        let start = try XCTUnwrap(Dates.instant("2029-01-01T00:00:00Z"))
        let queued = reopened.reminderQueue(at: start).events
        XCTAssertEqual(Set(queued.map { $0.0.id }), Set(expected.keys))
        for (item, date) in queued {
            XCTAssertEqual(date.timeIntervalSince(try XCTUnwrap(expected[item.id])), 0, accuracy: 0.000001)
        }
        XCTAssertEqual(reopened.pending, samples.count)
    }

    func testMyDayReflectsDraftDueDateAndImmediateChoices() async throws {
        let today = "2027-03-01"
        try await core.edit(nil, Scope.inbox.newTask("Invoice"))
        let initial = try await core.snapshot()
        let task = try XCTUnwrap(initial.activeTasks.first)
        var draft = TaskDraft(task)
        draft.due = today
        XCTAssertTrue(draft.inDay(today, current: task))

        // Removing the automatic inclusion is immediate. Saving the draft
        // later must preserve that choice without writing the due date twice.
        try await core.edit(task, Item.dayChange(today, included: false))
        let excluded = try await core.snapshot()
        let current = try XCTUnwrap(excluded.activeTasks.first)
        XCTAssertNil(current.due)
        XCTAssertFalse(draft.inDay(today, current: current))
        try await core.edit(draft.original, draft.changes)
        let saved = try await core.snapshot()
        let updated = try XCTUnwrap(saved.activeTasks.first)
        XCTAssertEqual(updated.due, today)
        XCTAssertFalse(updated.inDay(today))

        // Undo the exclusion, then move a task that was included by date only.
        try await core.edit(updated, ["excluded_day": .null])
        let automatic = try await core.snapshot()
        let included = try XCTUnwrap(automatic.activeTasks.first)
        var otherDraft = TaskDraft(task)
        otherDraft.notes = "Keep the latest due date"
        XCTAssertTrue(otherDraft.inDay(today, current: included))
        draft = TaskDraft(included)
        draft.due = nil
        XCTAssertFalse(draft.inDay(today, current: included))
        try await core.edit(included, Item.dayChange(today, included: true))
        let pinned = try await core.snapshot()
        XCTAssertTrue(draft.inDay(today, current: try XCTUnwrap(pinned.activeTasks.first)))
        try await core.edit(draft.original, draft.changes)
        let result = try await core.snapshot()
        XCTAssertNil(result.activeTasks.first?.due)
        XCTAssertEqual(result.items(in: .today, today: today).map(\.id), [task.id])
    }

    func testMoveListsAndUngroupWithoutLosingTasks() async throws {
        let first = try await core.edit(nil, ["title": .text("工作")], kind: .group)
        let second = try await core.edit(nil, ["title": .text("个人")], kind: .group)
        let id = try await core.edit(nil, ["title": .text("差旅"), "group": .text(first)], kind: .list)
        let task = try await core.edit(nil, Scope.list(id).newTask("订票"))
        var snapshot = try await Core(root: folder).snapshot()
        XCTAssertEqual(snapshot.listHierarchy.members[first]?.map(\.id), [id])
        XCTAssertEqual(snapshot.activeGroups.count, 2)
        let list = try XCTUnwrap(snapshot.activeLists.first)
        let group = try XCTUnwrap(snapshot.activeGroups.first { $0.id == second })
        snapshot.groups = []
        XCTAssertEqual(snapshot.listHierarchy.members[nil]?.map(\.id), [id])

        try await core.edit(group, ["title": .text("假期")], kind: .group)
        try await core.edit(list, ["group": .text(second)], kind: .list)
        snapshot = try await core.snapshot()
        XCTAssertNil(snapshot.listHierarchy.members[first])
        XCTAssertEqual(snapshot.listHierarchy.members[second]?.map(\.id), [id])
        XCTAssertEqual(snapshot.activeGroups.first { $0.id == second }?.title, "假期")

        try await core.edit(try XCTUnwrap(snapshot.activeLists.first), ["group": .null], kind: .list)
        snapshot = try await core.snapshot()
        XCTAssertEqual(snapshot.listHierarchy.members[nil]?.map(\.id), [id])
        try await core.edit(try XCTUnwrap(snapshot.activeLists.first), ["group": .text(second)], kind: .list)
        try await core.edit(group, ["deleted": .flag(true)], kind: .group)
        snapshot = try await Core(root: folder).snapshot()
        XCTAssertEqual(snapshot.activeGroups.map(\.id), [first])
        XCTAssertEqual(snapshot.listHierarchy.members[nil]?.map(\.id), [id])
        XCTAssertEqual(snapshot.items(in: .list(id), today: Dates.day()).map(\.id), [task])
    }

    func testTasksArrivingBeforeTheirListKeepTheirOriginalList() async throws {
        let list = try await core.edit(nil, ["title": .text("Trips")], kind: .list)
        let task = try await core.edit(nil, Scope.list(list).newTask("Reserve a seat"))
        var snapshot = try await core.snapshot()
        let today = Dates.day()
        XCTAssertTrue(snapshot.items(in: .inbox, today: today).isEmpty)
        XCTAssertEqual(snapshot.openCounts, [list: 1])
        let parent = try XCTUnwrap(snapshot.lists.first)
        snapshot.lists = []
        let visible = try XCTUnwrap(snapshot.items(in: .inbox, today: today).first)
        XCTAssertEqual(visible.id, task)
        XCTAssertEqual(snapshot.openCounts, ["inbox": 1])
        var draft = TaskDraft(visible)
        draft.notes = "Window seat"
        XCTAssertEqual(draft.list, list)
        XCTAssertEqual(draft.changes, ["notes": .text("Window seat")])

        try await core.edit(parent, ["deleted": .flag(true)], kind: .list)
        snapshot = try await core.snapshot()
        XCTAssertTrue(snapshot.items(in: .inbox, today: today).isEmpty)
        XCTAssertTrue(snapshot.openCounts.isEmpty)
    }

    func testWindowsEditIndependentFieldsButProtectStaleDraft() async throws {
        try await core.edit(nil, Scope.important.newTask("写周报"))
        let snapshot = try await core.snapshot()
        let original = try XCTUnwrap(snapshot.tasks.first)
        var draft = TaskDraft(original)
        draft.notes = "来自 iPad"
        let second = Core(root: folder)
        try await second.edit(original, ["title": .text("写月报")])
        try await core.edit(draft.original, draft.changes)
        draft.title = "另一个标题"
        do {
            try await core.edit(draft.original, draft.changes)
            XCTFail("覆盖了另一个窗口的标题")
        } catch {
            XCTAssertTrue(error.localizedDescription.contains("已更新") || error.localizedDescription.contains("changed while you were editing"))
        }
        let current = try await core.snapshot()
        XCTAssertEqual(current.tasks.first?.title, "写月报")
        XCTAssertEqual(current.tasks.first?.notes, "来自 iPad")
        XCTAssertEqual(current.tasks.first?.star, true)
    }

    func testScheduleRefreshProtectsEditedFields() async throws {
        try await core.edit(nil, Scope.inbox.newTask("Call"))
        let snapshot = try await core.snapshot()
        let item = try XCTUnwrap(snapshot.activeTasks.first)
        var draft = TaskDraft(item)
        draft.due = "2027-03-02"
        draft.notes = "Local"
        try await core.edit(item, ["due": .text("2027-03-03"), "notes": .text("Other window"),
                                   "remind": .text("2027-03-02T01:23:45Z")])
        let updated = try await core.snapshot()
        let current = try XCTUnwrap(updated.activeTasks.first)
        draft.refreshSchedule(from: current)
        XCTAssertEqual(draft.reminder, current.reminder)
        XCTAssertEqual(draft.changes, ["due": .text("2027-03-02"), "notes": .text("Local")])
        XCTAssertEqual(draft.original.heads["due"], item.heads["due"])
        XCTAssertEqual(draft.original.heads["notes"], item.heads["notes"])
        XCTAssertEqual(draft.original.heads["remind"], current.heads["remind"])
        do {
            try await core.edit(draft.original, draft.changes)
            XCTFail("An older draft overwrote the other window's edits.")
        } catch is DayplifyError {}
    }

    func testReminderEditsUseTheDisplayedMinuteAndPreserveImportedSeconds() async throws {
        try await core.edit(nil, Scope.inbox.newTask("Call"))
        let snapshot = try await core.snapshot()
        let task = try XCTUnwrap(snapshot.activeTasks.first)
        var draft = TaskDraft(task)
        let now = try XCTUnwrap(Dates.instant("2027-03-01T10:23:47Z"))
        draft.reminder = now.addingTimeInterval(3600)
        XCTAssertEqual(draft.reminder, Dates.instant("2027-03-01T11:23:00Z"))
        XCTAssertEqual(draft.changes["remind"], .text("2027-03-01T11:23:00Z"))

        try await core.edit(task, ["remind": .text("2027-03-01T09:12:34.1234567+08:00")])
        let imported = try await core.snapshot()
        draft = TaskDraft(try XCTUnwrap(imported.activeTasks.first))
        let reminder = try XCTUnwrap(draft.reminder)
        draft.reminder = reminder.addingTimeInterval(60)
        XCTAssertEqual(draft.changes["remind"], .text("2027-03-01T01:13:00Z"))
        draft.reminder = Dates.instant("2027-03-01T01:12:00Z")
        XCTAssertEqual(draft.reminder, reminder)
        XCTAssertNil(draft.changes["remind"])
        draft.reminder = nil
        XCTAssertEqual(draft.changes["remind"], .null)
    }

    func testReminderQueueRefillsWithoutAnyTaskEdits() async throws {
        let start = try XCTUnwrap(Dates.instant("2027-03-15T12:00:00Z"))
        for index in 1...61 {
            let date = start.addingTimeInterval(Double(index * 60))
            try await core.edit(nil, ["title": .text("Reminder \(index)"), "remind": .text(date.ISO8601Format())])
        }
        let snapshot = try await core.snapshot()
        let initial = snapshot.reminderQueue(at: start)
        XCTAssertEqual(initial.events.count, 60)
        XCTAssertEqual(initial.events.last?.0.title, "Reminder 60")
        XCTAssertEqual(initial.refillAt, start.addingTimeInterval(60))

        let refreshed = snapshot.reminderQueue(at: start.addingTimeInterval(60))
        XCTAssertEqual(refreshed.events.count, 60)
        XCTAssertEqual(refreshed.events.first?.0.title, "Reminder 2")
        XCTAssertEqual(refreshed.events.last?.0.title, "Reminder 61")
        XCTAssertNil(refreshed.refillAt)
    }

    func testDraftCannotMoveTaskToListDeletedInAnotherWindow() async throws {
        let listID = try await core.edit(nil, ["title": .text("出差")], kind: .list)
        let taskID = try await core.edit(nil, Scope.inbox.newTask("提交报销"))
        let state = try await core.snapshot()
        let list = try XCTUnwrap(state.activeLists.first)
        var draft = TaskDraft(try XCTUnwrap(state.activeTasks.first))
        draft.list = listID
        draft.notes = "核对票据"

        try await Core(root: folder).edit(list, ["deleted": .flag(true)], kind: .list)
        do {
            try await core.edit(draft.original, draft.changes)
            XCTFail("不能将任务移入刚被删除的列表")
        } catch is DayplifyError {
            // Keep the draft available so the user can select a different list.
        }
        let after = try await core.snapshot()
        let visible = try XCTUnwrap(after.activeTasks.first { $0.id == taskID })
        XCTAssertEqual(visible.list, "inbox")
        XCTAssertEqual(visible.notes, "")
        XCTAssertEqual(after.pending, 3)

        draft.list = "inbox"
        try await core.edit(draft.original, draft.changes)
        let saved = try await core.snapshot()
        XCTAssertEqual(saved.activeTasks.first?.notes, "核对票据")
    }

    func testRenameNewStepWhileEditingNotes() async throws {
        try await core.capture(title: "提交报销", today: true)
        let state = try await core.snapshot()
        let task = try XCTUnwrap(state.tasks.first)
        var draft = TaskDraft(task)
        draft.notes = "还在编辑"
        let key = "step:" + UUID().uuidString
        try await core.edit(task, [key: .step(Step(title: "发票"))])
        let withStep = try await core.snapshot()
        draft.beginRenaming(key, in: try XCTUnwrap(withStep.tasks.first))
        draft.stepTitle = "核对发票"
        try await core.edit(draft.original, draft.changes)
        let saved = try await core.snapshot()
        XCTAssertEqual(saved.tasks.first?.steps.first?.value.title, "核对发票")
        XCTAssertEqual(saved.tasks.first?.notes, "还在编辑")
        XCTAssertEqual(saved.tasks.first?.steps.count, 1)
    }

    func testOpeningImportedTaskDoesNotTrimUntouchedTitles() async throws {
        let url = folder.appendingPathComponent("titles.json")
        let json = """
        {"value":[{"id":"list","displayName":"  👩🏽‍💻 旅行  ","tasks":[
            {"id":"todo","title":"  Project  ","status":"notStarted",
             "checklistItems":[{"id":"s1","displayName":"  First  ","isChecked":false}]}
        ]}]}
        """
        try Data(json.utf8).write(to: url)
        let preview = try await core.importGraph(url)
        _ = try await core.importGraph(url, proof: preview.proof)
        let snapshot = try await core.snapshot()
        let list = try XCTUnwrap(snapshot.activeLists.first)
        XCTAssertEqual(list.title, "  👩🏽‍💻 旅行  ")
        XCTAssertNil(list.title.editedTitle(from: list.title))
        XCTAssertEqual("  👩🏽‍💻 新名称  ".editedTitle(from: list.title), "👩🏽‍💻 新名称")
        let task = try XCTUnwrap(snapshot.activeTasks.first)
        let key = try XCTUnwrap(task.steps.first?.key)
        var draft = TaskDraft(task)
        XCTAssertFalse(draft.isDirty)
        draft.beginRenaming(key, in: task)
        XCTAssertFalse(draft.isDirty)
        draft.notes = "New note"
        XCTAssertEqual(draft.changes, ["notes": .text("New note")])
        try await core.edit(draft.original, draft.changes)
        let saved = try await core.snapshot()
        XCTAssertEqual(saved.activeTasks.first?.title, "  Project  ")
        XCTAssertEqual(saved.activeTasks.first?.steps.first?.value.title, "  First  ")
        draft.title = "Project"
        draft.stepTitle = " Edited "
        XCTAssertEqual(draft.changes["title"], .text("Project"))
        guard case let .step(edited) = draft.changes[key] else { return XCTFail("No step edit") }
        XCTAssertEqual(edited.title, "Edited")
    }

    func testSavingPreservesExactUnicodeEdits() async throws {
        let key = "step:" + UUID().uuidString
        try await core.edit(nil, ["title": .text("神"), "notes": .text("Café"),
                                  key: .step(Step(title: "塚"))])
        let state = try await core.snapshot()
        let task = try XCTUnwrap(state.activeTasks.first)
        var draft = TaskDraft(task)
        draft.title = "\u{FA19}"
        draft.notes = "Cafe\u{301}"
        draft.beginRenaming(key, in: task)
        draft.stepTitle = "\u{FA10}"
        XCTAssertTrue(draft.isDirty)
        XCTAssertEqual(Set(draft.changes.keys), ["title", "notes", key])
        if draft.isDirty { try await core.edit(draft.original, draft.changes) }

        // Swift String equality considers these different spellings equivalent.
        let reopened = try await Core(root: folder).snapshot()
        let saved = try XCTUnwrap(reopened.activeTasks.first)
        XCTAssertEqual(Array(saved.title.utf8), Array(draft.title.utf8))
        XCTAssertEqual(Array(saved.notes.utf8), Array(draft.notes.utf8))
        XCTAssertEqual(Array(try XCTUnwrap(saved.steps.first).value.title.utf8), Array(draft.stepTitle.utf8))
        XCTAssertFalse(TaskDraft(saved).isDirty)
    }

    func testSavingAStepPreservesRetypedText() async throws {
        try await core.edit(nil, ["title": .text("Report")])
        let snapshot = try await core.snapshot()
        var draft = TaskDraft(try XCTUnwrap(snapshot.activeTasks.first))
        draft.newStep = "Review"
        let submitted = draft.newStepRevision
        draft.newStep = ""
        draft.newStep = "Review"
        draft.finishAddingStep(submitted)
        XCTAssertEqual(draft.newStep, "Review")
        XCTAssertTrue(draft.isDirty)
        draft.finishAddingStep(draft.newStepRevision)
        XCTAssertTrue(draft.newStep.isEmpty)
        XCTAssertFalse(draft.isDirty)

        draft.newStep = "神"
        let pending = draft.newStepRevision
        draft.newStep = "神"
        XCTAssertEqual(draft.newStepRevision, pending)
        draft.newStep = "\u{FA19}"
        draft.finishAddingStep(pending)
        XCTAssertEqual(Array(draft.newStep.utf8), Array("\u{FA19}".utf8))
    }

    func testDeletedStepDuringRenameDoesNotTrapOtherEdits() async throws {
        let key = "step:" + UUID().uuidString
        try await core.edit(nil, ["title": .text("Receipt"), key: .step(Step(title: "Check"))])
        let first = try await core.snapshot()
        let task = try XCTUnwrap(first.activeTasks.first)
        var draft = TaskDraft(task)
        draft.beginRenaming(key, in: task)
        draft.stepTitle = "  "
        XCTAssertFalse(draft.canSave(in: task))
        draft.stepTitle = "Check total"
        draft.notes = "Keep this note"
        draft.newStep = "Submit"
        XCTAssertTrue(draft.canSave(in: task))

        try await Core(root: folder).edit(task, [key: .null])
        let second = try await core.snapshot()
        let current = try XCTUnwrap(second.activeTasks.first)
        XCTAssertTrue(draft.renamedStepMissing(in: current))
        XCTAssertFalse(draft.canSave(in: current))
        XCTAssertEqual(draft.stepTitle, "Check total")
        draft.cancelRename()
        XCTAssertTrue(draft.canSave(in: current))
        XCTAssertEqual(draft.newStep, "Submit")
        XCTAssertNil(draft.changes[key])
        try await core.edit(draft.original, draft.changes)
        let saved = try await core.snapshot()
        XCTAssertEqual(saved.activeTasks.first?.notes, "Keep this note")
        XCTAssertTrue(try XCTUnwrap(saved.activeTasks.first).steps.isEmpty)
    }

    func testListEmojiIsSeparateFromTheEditableTitle() async throws {
        let title = "👩🏽‍💻 工作"
        let id = try await core.edit(nil, ["title": .text(title)], kind: .list)
        let snapshot = try await core.snapshot()
        let list = try XCTUnwrap(snapshot.activeLists.first)
        XCTAssertEqual(snapshot.listName(id), title)
        XCTAssertEqual(list.list_icon, ListIcon(emoji: "👩🏽‍💻", label: "工作"))
        try await core.edit(list, ["title": .text("工作")], kind: .list)
        let renamed = try await core.snapshot()
        XCTAssertEqual(renamed.listName(id), "工作")
        XCTAssertNil(renamed.activeLists.first?.list_icon)
    }

    func testListTrashAndDuplicateCompletion() async throws {
        let id = try await core.edit(nil, ["title": .text("待读")], kind: .list)
        try await core.edit(nil, Scope.list(id).newTask("读完第一章"))
        let data = try await core.snapshot()
        let list = try XCTUnwrap(data.lists.first)
        let item = try XCTUnwrap(data.tasks.first)
        try await core.edit(item, ["done": .flag(true)])
        try await Core(root: folder).edit(item, ["done": .flag(true)])
        try await core.edit(list, ["deleted": .flag(true)], kind: .list)
        let hidden = try await core.snapshot()
        XCTAssertTrue(hidden.activeTasks.isEmpty)
        XCTAssertEqual(hidden.pending, 4)
        let trash = try XCTUnwrap(hidden.lists.first)
        XCTAssertTrue(trash.recentlyDeleted())
        try await core.edit(trash, ["deleted": .flag(false)], kind: .list)
        let restored = try await core.snapshot()
        XCTAssertEqual(restored.activeTasks.first?.done, true)
        XCTAssertEqual(restored.activeTasks.count, 1)
    }

    func testMicrosoftSignInRequestAndCancellationWithoutNetwork() async throws {
        let start = try await core.startMicrosoftImport()
        let url = try XCTUnwrap(URLComponents(url: start.url, resolvingAgainstBaseURL: false))
        func parameter(_ name: String) -> String? {
            url.queryItems?.first { $0.name == name }?.value
        }
        XCTAssertEqual(url.scheme, "https")
        XCTAssertEqual(url.host, "login.microsoftonline.com")
        XCTAssertEqual(parameter("client_id"), "74cd0121-aefb-4b96-96b5-5d41fb95eea9")
        XCTAssertEqual(parameter("redirect_uri"), "msauth.com.wxriw.dayplify://auth")
        XCTAssertEqual(parameter("response_type"), "code")
        let scope = try XCTUnwrap(parameter("scope"))
        XCTAssertTrue(scope.hasSuffix("Tasks.Read"))
        XCTAssertFalse(scope.contains("offline_access"))
        XCTAssertEqual(parameter("code_challenge_method"), "S256")
        XCTAssertFalse((parameter("code_challenge") ?? "").isEmpty)
        XCTAssertFalse((parameter("state") ?? "").isEmpty)
        XCTAssertNil(parameter("code_verifier"))
        XCTAssertNil(parameter("client_secret"))
        do {
            _ = try await core.microsoftImportData(session: start.session, proof: "not-a-preview")
            XCTFail("A session without a preview must not export data.")
        } catch {
            XCTAssertFalse(error.localizedDescription.contains(start.session))
        }
        await core.cancelMicrosoftImport(session: start.session)
        do {
            _ = try await core.previewMicrosoftImport(session: start.session, ids: ["sample"], attachments: false)
            XCTFail("A cancelled import must not produce a preview.")
        } catch {
            XCTAssertFalse(error.localizedDescription.contains(start.session))
        }
        let retry = try await core.startMicrosoftImport()
        XCTAssertTrue(start.session != retry.session)
        do {
            let callback = try XCTUnwrap(URL(string: "msauth.com.wxriw.dayplify://auth?code=private-example&state=wrong"))
            _ = try await core.microsoftLists(session: retry.session, callback: callback)
            XCTFail("A mismatched state must be rejected before token exchange.")
        } catch {
            XCTAssertFalse(error.localizedDescription.contains("private-example"))
        }
        await core.cancelMicrosoftImport(session: retry.session)
        let snapshot = try await core.snapshot()
        XCTAssertTrue(snapshot.tasks.isEmpty)
        XCTAssertTrue(snapshot.lists.isEmpty)
    }

    func testImportProofDeduplicationAndLocalFiles() async throws {
        let url = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "graph-todo", withExtension: "json"))
        let preview = try await core.importGraph(url)
        XCTAssertEqual(preview.summary.tasks, 2)
        XCTAssertEqual(preview.summary.attachments, 1)
        let before = try await core.snapshot()
        XCTAssertTrue(before.tasks.isEmpty)
        _ = try await core.importGraph(url, proof: preview.proof)
        let again = try await core.importGraph(url)
        XCTAssertEqual(again.summary.skipped, 3)
        let state = try await core.snapshot()
        XCTAssertNotNil(state.tasks.first { $0.done }?.completed_at)
        let task = try XCTUnwrap(state.tasks.first { !$0.files.isEmpty })
        let file = try XCTUnwrap(task.files.first?.value)
        let destination = folder.appendingPathComponent("导出.txt")
        try await core.export(file, to: destination, login: nil)
        XCTAssertEqual(try Data(contentsOf: destination), Data("Invoice".utf8))
        try await core.attach(to: task, url: destination)
        let reopened = try await Core(root: folder).snapshot()
        XCTAssertEqual(reopened.tasks.first { $0.id == task.id }?.files.count, 2)
        XCTAssertTrue(reopened.cached.contains(file.hash))
    }

    func testSharedLinkKeepsLongCaptionAndUsesHostForBlankName() async throws {
        let url = try XCTUnwrap(URL(string: "https://example.org/trip"))
        let text = "Travel details\n" + String(repeating: "旅行", count: 800)
        let draft = SharedTaskDraft(text: text, link: url)
        XCTAssertEqual(draft.title, "Travel details")
        try await core.capture(title: draft.title, notes: draft.notes, today: false)
        let snapshot = try await core.snapshot()
        XCTAssertEqual(snapshot.activeTasks.first?.notes, text + "\n" + url.absoluteString)
        let fallback = SharedTaskDraft(text: "", link: url, suggestedName: "  ")
        XCTAssertEqual(fallback.title, "example.org")
        XCTAssertEqual(fallback.notes, url.absoluteString)
        let short = SharedTaskDraft(text: "", link: url, suggestedName: "Trip")
        XCTAssertEqual(short.title, "Trip")
        XCTAssertEqual(short.notes, url.absoluteString)
        let otherLink = "Trip\nhttps://example.org/trip-2"
        XCTAssertEqual(SharedTaskDraft(text: otherLink, link: url).notes, otherLink + "\n" + url.absoluteString)
        let sameLink = "Trip\nRead " + url.absoluteString + " for details"
        XCTAssertEqual(SharedTaskDraft(text: sameLink, link: url).notes, sameLink)
        let punctuated = "行程\n链接：" + url.absoluteString + "。"
        XCTAssertEqual(SharedTaskDraft(text: punctuated, link: url).notes, punctuated)
    }

    func testSharedLinkMatchesUnicodeTextWithoutReplacingOtherLinks() async throws {
        let link = try XCTUnwrap(URL(string: "https://example.org/%E6%97%85%E8%A1%8C?query=%E6%9C%BA%E7%A5%A8"))
        let text = "行程\n链接：https://example.org/旅行?query=机票。"
        let draft = SharedTaskDraft(text: text, link: link)
        try await core.capture(title: draft.title, notes: draft.notes, today: false)
        let reopened = try await Core(root: folder).snapshot()
        XCTAssertEqual(reopened.activeTasks.first?.notes, text)

        // The detector can infer HTTPS from a bare domain. Neither that nor a
        // longer link containing our URL is the explicit link being shared.
        let other = "行程\nexample.org/旅行?query=机票\nhttps://example.org/旅行?query=机票预订"
        XCTAssertEqual(SharedTaskDraft(text: other, link: link).notes, other + "\n" + link.absoluteString)
    }

    func testSharedTextPreservesWholeCharactersWithinTitleByteLimit() async throws {
        let family = "👨🏽‍👩🏽‍👧🏽‍👦🏽"
        let text = String(repeating: family, count: 120)
        let draft = SharedTaskDraft(text: text)
        XCTAssertEqual(draft.title, String(repeating: family, count: 4096 / family.utf8.count))
        try await core.capture(title: draft.title, notes: draft.notes, today: false)
        let snapshot = try await core.snapshot()
        XCTAssertEqual(snapshot.activeTasks.first?.notes, text)
        XCTAssertEqual(SharedTaskDraft(text: "Short").notes, "")
        XCTAssertEqual(SharedTaskDraft(text: String(repeating: "a", count: 121)).title.count, 120)
    }

    func testWidgetCannotCompleteRenamedTaskFromAnOldLabel() async throws {
        let id = try await core.capture(title: "Book travel", today: true)
        let snapshot = try await core.snapshot()
        let displayed = try XCTUnwrap(snapshot.activeTasks.first)
        try await core.edit(displayed, ["title": .text("Cancel travel")])
        let widget = Core(root: folder)
        try await widget.completeToday(id, version: displayed.widgetVersion)
        let refreshed = try await widget.snapshot()
        let renamed = try XCTUnwrap(refreshed.activeTasks.first)
        XCTAssertFalse(renamed.done)
        XCTAssertEqual(renamed.title, "Cancel travel")
        try await widget.completeToday(id, version: renamed.widgetVersion)
        let completed = try await core.snapshot()
        XCTAssertEqual(completed.activeTasks.first?.done, true)
    }

    func testTaskLinkMatchesCanonicalIDForEitherUUIDCase() async throws {
        let id = try await core.capture(title: "Trip", today: false)
        for rawID in [id, id.uppercased()] {
            let link = try XCTUnwrap(URL(string: "dayplify://task/" + rawID + "?workspace=Offline"))
            XCTAssertEqual(link.dayplifyTaskID, id)
        }
        XCTAssertNil(URL(string: "dayplify://task/invalid")?.dayplifyTaskID)
        XCTAssertNil(URL(string: "dayplify://today/" + id)?.dayplifyTaskID)
    }

    func testOfflineShareAndStaleWidgetTap() async throws {
        let id = try await core.edit(nil, ["title": .text("待读")], kind: .list)
        let share = Core(root: folder)
        let widget = Core(root: folder)
        let key = try await share.capture(title: "了解 SwiftUI", list: id,
                                          notes: "https://example.org/", today: true)
        let state = try await core.snapshot()
        XCTAssertEqual(state.items(in: .today, today: Dates.day()).first?.list, id)
        XCTAssertEqual(state.activeTasks.first?.notes, "https://example.org/")
        let version = try XCTUnwrap(state.activeTasks.first).widgetVersion
        try await widget.completeToday(key, version: version)
        let completed = try await core.snapshot()
        let item = try XCTUnwrap(completed.activeTasks.first)
        XCTAssertTrue(item.done)
        try await core.edit(item, ["done": .flag(false)])
        try await widget.completeToday(key, version: version)
        let reopened = try await Core(root: folder).snapshot()
        XCTAssertEqual(reopened.activeTasks.first?.done, false)
        XCTAssertEqual(reopened.pending, 4)
    }

    func testRejectedConnectionDoesNotBind() async throws {
        do {
            _ = try await Core(root: Workspaces(base: folder).profiles).authenticate(
                url: "http://example.invalid", username: "test", password: "test-password", register: false)
            XCTFail("远程地址需要 HTTPS")
        } catch {
            XCTAssertTrue(error.localizedDescription.contains("HTTPS"))
        }
        let state = try await core.snapshot()
        XCTAssertNil(state.server)
    }

    func testOfflineAndAccountFoldersStaySeparateAcrossLaunches() async throws {
        let spaces = Workspaces(base: folder)
        let first = String(repeating: "a", count: 64)
        let second = String(repeating: "b", count: 64)
        XCTAssertEqual(try spaces.selected(), Workspaces.offline)
        for name in [Workspaces.offline, first, second] {
            try spaces.select(name)
            // Simulate a restore of an unbound database into a profile directory.
            let active = Core(root: try spaces.folder(for: name))
            let initial = try await active.snapshot()
            XCTAssertTrue(initial.tasks.isEmpty)
            try await active.capture(title: name, today: true)
        }
        for name in [first, second, Workspaces.offline] {
            try spaces.select(name)
            let reopened = try Workspaces(base: folder).activeCore()
            XCTAssertEqual(reopened.root, try spaces.folder(for: name))
            if name != Workspaces.offline {
                do {
                    _ = try await reopened.snapshot()
                    XCTFail("An unbound database was shown as an account")
                } catch is WorkspaceUnavailable {}
                do {
                    try await reopened.capture(title: "Wrong library", today: true)
                    XCTFail("An extension wrote into an unbound database")
                } catch is WorkspaceUnavailable {}
            }
            let source = name == Workspaces.offline ? reopened : Core(root: reopened.root)
            let state = try await source.snapshot()
            XCTAssertEqual(state.tasks.map(\.title), [name])
        }
        for invalid in ["../Personal", "", "123", String(repeating: "A", count: 64), first + "/.."] {
            XCTAssertThrowsError(try spaces.select(invalid))
        }
        XCTAssertEqual(try spaces.selected(), Workspaces.offline)
    }

    func testMissingProfileDoesNotCreateAnUnboundDatabase() async throws {
        let spaces = Workspaces(base: folder)
        let name = String(repeating: "a", count: 64)
        try spaces.select(name)
        let extensionCore = try spaces.activeCore()
        do {
            try await extensionCore.capture(title: "Wrong library", today: true)
            XCTFail("The missing library was created")
        } catch is WorkspaceUnavailable {}
        let database = try spaces.folder(for: name).appendingPathComponent("dayplify.db")
        XCTAssertFalse(FileManager.default.fileExists(atPath: database.path))
        try spaces.select(Workspaces.offline)
        try await spaces.activeCore().capture(title: "Local", today: true)
        let local = try await spaces.activeCore().snapshot()
        XCTAssertEqual(local.tasks.map(\.title), ["Local"])
    }

    func testExtensionAndDraftVisitsSurviveRestartButNotSwitches() async throws {
        let spaces = Workspaces(base: folder)
        let other = String(repeating: "b", count: 64)
        let legacyFile = folder.appendingPathComponent("active-workspace")
        let initial = try spaces.activeCore()
        try Workspaces.offline.write(to: legacyFile, atomically: true, encoding: .utf8)
        XCTAssertTrue(try spaces.isCurrent(initial))
        let id = try await initial.capture(title: "Shared task", today: true)
        try await initial.edit(nil, ["title": .text("Shared list")], kind: .list)
        let original = try await initial.snapshot()
        let old = try XCTUnwrap(original.activeTasks.first)
        let list = try XCTUnwrap(original.activeLists.first)
        var draft = TaskDraft(old)
        draft.notes = "Delayed edit"
        let reopened = try Workspaces(base: folder).activeCore()
        let refreshed = try await reopened.snapshot()
        XCTAssertEqual(reopened.visitID, initial.visitID)
        XCTAssertTrue(draft.canSave(in: refreshed.activeTasks.first))
        XCTAssertEqual(refreshed.activeTasks.first?.widgetVersion, old.widgetVersion)
        XCTAssertThrowsError(try spaces.select("../invalid"))
        XCTAssertTrue(try spaces.isCurrent(initial))

        // Rolling back a failed account switch must restore the original ID.
        try spaces.select(other)
        try spaces.select(Workspaces.offline, visitID: XCTUnwrap(initial.visitID))
        XCTAssertTrue(try spaces.isCurrent(initial))
        for _ in 0..<25 {
            try spaces.select(other)
            try spaces.select(Workspaces.offline)
            XCTAssertFalse(try spaces.isCurrent(initial))
            let current = try spaces.activeCore()
            let state = try await current.snapshot()
            let task = try XCTUnwrap(state.activeTasks.first)
            XCTAssertEqual(task.id, id)
            XCTAssertEqual(task.heads, old.heads)
            XCTAssertFalse(draft.canSave(in: task))
            XCTAssertNotEqual(task.dragToken(.task), old.dragToken(.task))
            XCTAssertNotEqual(state.activeLists.first?.dragToken(.list), list.dragToken(.list))
            do {
                try await current.edit(old, draft.changes)
                XCTFail("A stale draft edited the reopened database")
            } catch is CancellationError {}
            do {
                try await initial.capture(title: "Stale share", today: true)
                XCTFail("A stale share sheet wrote to the reopened database")
            } catch let error as DayplifyError {
                XCTAssertEqual(error.message, String(localized: "The workspace changed. Try again."))
            }
            do {
                try await initial.completeToday(id, version: old.widgetVersion)
                XCTFail("A stale widget accessed the reopened database")
            } catch let error as DayplifyError {
                XCTAssertEqual(error.message, String(localized: "The workspace changed. Try again."))
            }
            try await current.completeToday(id, version: old.widgetVersion)
        }
        let last = try await spaces.activeCore().snapshot()
        XCTAssertEqual(last.tasks.count, 1)
        XCTAssertEqual(last.tasks.first?.done, false)
        XCTAssertEqual(last.tasks.first?.notes, "")
    }

    // Opt in only for a disposable loopback server with registration enabled.
    func testRegisterLoginAndRevokeOnLoopback() async throws {
        guard let url = ProcessInfo.processInfo.environment["DAYPLIFY_TEST_SERVER"],
              URL(string: url)?.host == "127.0.0.1" else {
            throw XCTSkip("Set DAYPLIFY_TEST_SERVER to a disposable loopback server.")
        }
        let spaces = Workspaces(base: folder)
        let auth = Core(root: spaces.profiles)
        let user = "test-" + String(UUID().uuidString.prefix(10)).lowercased()
        let password = UUID().uuidString + " "
        let first = try await auth.authenticate(url: url, username: user, password: password, register: true)
        let firstCore = try spaces.core(for: first.profile)
        try await firstCore.capture(title: "Private task", today: true)
        let initial = try await firstCore.snapshot()
        let task = try XCTUnwrap(initial.activeTasks.first)
        let source = folder.appendingPathComponent("收据 📎.txt")
        let bytes = Data("Test attachment".utf8)
        try bytes.write(to: source)
        try await firstCore.attach(to: task, url: source)
        try await firstCore.sync(first)

        // An independent installation must receive the task and be able to
        // fetch its attachment without relying on the uploader's file cache.
        let peer = Workspaces(base: folder.appendingPathComponent("peer"))
        let peerLogin = try await Core(root: peer.profiles).authenticate(
            url: url, username: user, password: password, register: false)
        let peerCore = try peer.core(for: peerLogin.profile)
        try await peerCore.sync(peerLogin)
        let received = try await peerCore.snapshot(for: peerLogin)
        let copy = try XCTUnwrap(received.activeTasks.first)
        XCTAssertEqual(copy.id, task.id)
        let file = try XCTUnwrap(copy.files.first?.value)
        XCTAssertEqual(file.name, source.lastPathComponent)
        XCTAssertFalse(received.cached.contains(file.hash))
        let destination = folder.appendingPathComponent("download.txt")
        try await peerCore.export(file, to: destination, login: peerLogin)
        XCTAssertEqual(try Data(contentsOf: destination), bytes)
        try await peerCore.edit(copy, ["notes": .text("From peer")])
        try await peerCore.sync(peerLogin)
        try await firstCore.sync(first)
        let merged = try await firstCore.snapshot(for: first)
        XCTAssertEqual(merged.activeTasks.map(\.notes), ["From peer"])
        XCTAssertEqual(merged.pending, 0)

        // Edit an existing line offline while the other device appends a new one.
        let current = try await peerCore.snapshot(for: peerLogin)
        try await firstCore.edit(XCTUnwrap(merged.activeTasks.first), ["notes": .text("Revised")])
        try await peerCore.edit(XCTUnwrap(current.activeTasks.first), ["notes": .text("From peer\nAdded")])
        try await peerCore.sync(peerLogin)
        try await firstCore.sync(first)
        try await peerCore.sync(peerLogin)
        for snapshot in [try await firstCore.snapshot(for: first), try await peerCore.snapshot(for: peerLogin)] {
            XCTAssertEqual(snapshot.activeTasks.map(\.notes), ["Revised\nAdded"])
            XCTAssertTrue(try XCTUnwrap(snapshot.activeTasks.first).conflicts.isEmpty)
            XCTAssertEqual(snapshot.pending, 0)
        }
        try await peerCore.logout(peerLogin)

        let second = try await auth.authenticate(url: url, username: user + "-b", password: password, register: true)
        let secondCore = try spaces.core(for: second.profile)
        XCTAssertNotEqual(first.profile, second.profile)
        for wrong in [Workspaces.offline, first.profile] {
            let misplaced = Core(root: secondCore.root, workspace: wrong)
            do {
                try await misplaced.capture(title: "Wrong profile", today: true)
                XCTFail("The wrong workspace accepted an edit")
            } catch is WorkspaceUnavailable {}
        }
        do {
            _ = try await secondCore.snapshot(for: first)
            XCTFail("Wrong account metadata accepted")
        } catch is WorkspaceUnavailable {}
        try await secondCore.sync(second)
        let otherTasks = try await secondCore.snapshot()
        XCTAssertTrue(otherTasks.tasks.isEmpty)
        try await secondCore.logout(second)
        try await firstCore.logout(first)
        do {
            try await firstCore.sync(first)
            XCTFail("Signed-out session still accepted")
        } catch is DayplifyError {}
        let again = try await auth.authenticate(url: url, username: user.uppercased(), password: password, register: false)
        XCTAssertEqual(first.profile, again.profile)
        XCTAssertEqual(first.account_id, again.account_id)
        XCTAssertFalse(first.token == again.token)
        try await firstCore.sync(again)
        let reopened = try await firstCore.snapshot()
        XCTAssertEqual(reopened.tasks.map(\.title), ["Private task"])
        let local = try await spaces.activeCore().snapshot()
        XCTAssertTrue(local.tasks.isEmpty)
        try await firstCore.logout(again)
    }
}
