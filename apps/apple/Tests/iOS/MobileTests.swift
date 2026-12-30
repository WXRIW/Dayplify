import AppIntents
import SwiftUI
import XCTest
@testable import Dayplify

@MainActor
final class MobileTests: XCTestCase {
    func testTaskHintsWrapAsUnitsAndScaleWithText() throws {
        func height(_ width: CGFloat, _ size: DynamicTypeSize) throws -> CGFloat {
            let line = TaskMetadataLine {
                Color.clear.frame(width: 30, height: 20).taskHint()
                Color.clear.frame(width: 30, height: 20).taskHint()
            }.frame(width: width).environment(\.dynamicTypeSize, size)
            return try XCTUnwrap(ImageRenderer(content: line).uiImage).size.height
        }
        let single = try height(100, .large)
        XCTAssertEqual(try height(72, .large), single)
        XCTAssertGreaterThan(try height(71, .large), single)
        XCTAssertGreaterThan(try height(72, .accessibility3), single)
    }

    func testMicrosoftAuthorizationPages() throws {
        XCTAssertNotNil(UIImage(named: "DayplifyMark"))
        let cancelled = String(localized: "Sign in again to continue importing from Microsoft To Do.")
        let examples: [(MicrosoftSignInResult, ColorScheme)] = [
            (.granted, .light),
            (.incomplete(cancelled), .dark),
            (.empty, .light)
        ]
        let tablet = UIDevice.current.userInterfaceIdiom == .pad
        let width: CGFloat = tablet ? 600 : 375
        let height: CGFloat = tablet ? 640 : 720
        for (result, scheme) in examples {
            let view = MicrosoftSignInPage(result: result, busy: false, proceed: {}, close: {})
                .frame(width: width, height: height)
                .background(MicrosoftSignInPage.background(for: scheme))
                .environment(\.colorScheme, scheme)
            let image = try XCTUnwrap(ImageRenderer(content: view).uiImage)
            XCTAssertEqual(image.size, CGSize(width: width, height: height))
        }
        XCTAssertEqual(MicrosoftSignInResult.granted.actionTitle, String(localized: "Choose Lists"))
        XCTAssertEqual(MicrosoftSignInResult.empty.actionTitle, String(localized: "Sign In Again"))
        XCTAssertEqual(MicrosoftSignInResult.incomplete(cancelled).detail, cancelled)
    }

    func testMicrosoftAuthorizationFailureCanBeDismissed() {
        let flow = TodoImport()
        flow.signIn(Library.shared) // No presentation window. No network request.
        guard case .authorization(.incomplete) = flow.phase else {
            return XCTFail("Expected a retryable sign-in result.")
        }
        XCTAssertFalse(flow.active)
        flow.cancel()
        XCTAssertNil(flow.signInResult)
    }

    func testMicrosoftSignInRejectsOtherCallbackDestinations() throws {
        let types = try XCTUnwrap(Bundle.main.object(forInfoDictionaryKey: "CFBundleURLTypes") as? [[String: Any]])
        let schemes = types.flatMap { $0["CFBundleURLSchemes"] as? [String] ?? [] }
        XCTAssertTrue(schemes.contains("dayplify"))
        XCTAssertTrue(schemes.contains("msauth.com.wxriw.dayplify"))
        let redirect = "msauth.com.wxriw.dayplify://auth"
        XCTAssertTrue(MicrosoftAuthorization.accepts(try XCTUnwrap(URL(string: redirect + "?code=x&state=y"))))
        for value in ["dayplify://auth", "msauth.com.wxriw.dayplify://user@auth",
                      redirect + ".example", redirect + ":123", redirect + "/other", redirect + "#code=x"] {
            XCTAssertFalse(MicrosoftAuthorization.accepts(try XCTUnwrap(URL(string: value))))
        }
    }

    func testMicrosoftToDoSelectionUsesIDsForIdenticallyNamedLists() throws {
        let data = Data(#"[{"id":"b","name":"Home","shared":true},{"id":"a","name":"Home","shared":false}]"#.utf8)
        var selection = MicrosoftSelection(try JSONDecoder().decode([MicrosoftList].self, from: data))
        XCTAssertTrue(selection.attachments)
        XCTAssertTrue(selection.allSelected)
        XCTAssertEqual(selection.ids, ["b", "a"])
        XCTAssertTrue(selection.lists[0].shared)
        selection.selected.remove("b")
        XCTAssertFalse(selection.allSelected)
        XCTAssertEqual(selection.ids, ["a"])
        selection.attachments = false
        selection.allSelected = false
        XCTAssertTrue(selection.ids.isEmpty)
        selection.allSelected = true
        XCTAssertEqual(selection.ids, ["b", "a"])
        XCTAssertFalse(selection.attachments)
    }

    func testTaskWithAllMetadata() async throws {
        let library = Library.shared
        guard library.testing else { throw DayplifyError("测试需要隔离资料库。") }
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        let core = Core(root: root)
        defer { try? FileManager.default.removeItem(at: root) }
        let stepKey = "step:" + UUID().uuidString
        try await core.edit(nil, ["title": .text("Receipt"), "due": .text(Dates.day()),
            "remind": .text(Date.now.addingTimeInterval(7200).ISO8601Format()),
            "notes": .text("Invoice"), stepKey: .step(Step(title: "Verify"))])
        let state = try await core.snapshot()
        let receipt = root.appendingPathComponent("invoice.txt")
        try Data("Invoice".utf8).write(to: receipt)
        try await core.attach(to: try XCTUnwrap(state.tasks.first), url: receipt)
        let final = try await core.snapshot()
        let item = try XCTUnwrap(final.tasks.first)
        let row = TaskRow(task: item, scope: .today, selected: false, open: {})
            .environmentObject(library)
        let sample = VStack(spacing: 12) {
            row.frame(width: 500)
            row.frame(width: 305)
            row.frame(width: 305).dynamicTypeSize(.xxLarge)
        }
        let renderer = ImageRenderer(content: sample.padding().background(.background))
        renderer.scale = 3
        XCTAssertNotNil(renderer.uiImage)
    }

    func testAppGroupShortcutAndWidgetWrite() async throws {
        let library = Library.shared
        guard library.testing else { throw DayplifyError("测试需要隔离资料库。") }
        let group = try XCTUnwrap(Bundle.main.object(forInfoDictionaryKey: "DayplifyAppGroup") as? String)
        let container = try XCTUnwrap(FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group))
        let folder = try XCTUnwrap(library.core.root)
        XCTAssertTrue(folder.resolvingSymlinksInPath().path.hasPrefix(container.resolvingSymlinksInPath().path + "/"))
        XCTAssertNotEqual(folder, try Workspaces.shared.folder(for: Workspaces.offline))
        await library.activate()
        let shortcut = AddDayplifyTask()
        shortcut.name = "买咖啡豆"
        shortcut.today = true
        _ = try await shortcut.perform()
        let widget = Core(root: folder)
        let read = try await widget.snapshot()
        let item = try XCTUnwrap(read.items(in: .today, today: Dates.day()).first)
        XCTAssertEqual(item.title, "买咖啡豆")
        try await widget.completeToday(item.id, version: item.widgetVersion)
        await library.reload()
        XCTAssertEqual(library.data.activeTasks.first?.done, true)
        XCTAssertEqual(library.data.pending, 2)
    }
}
