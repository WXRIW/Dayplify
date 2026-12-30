import SwiftUI
import AppIntents
import WidgetKit

@main
struct DayplifyMobile: App {
    @StateObject private var store = Library.shared

    var body: some Scene {
        WindowGroup {
            WorkspaceView().environmentObject(store)
        }
    }
}

struct AddDayplifyTask: AppIntent {
    static var title: LocalizedStringResource = "Add a task"
    static var description = IntentDescription("Add a task offline to Tasks or My Day in Dayplify.")
    static var openAppWhenRun = false

    @Parameter(title: "Task name", requestValueDialog: "What task would you like to add?")
    var name: String

    @Parameter(title: "Include in My Day", default: true)
    var today: Bool

    func perform() async throws -> some IntentResult & ProvidesDialog {
        try await Library.shared.core.capture(title: name, today: today)
        WidgetCenter.shared.reloadAllTimelines()
        await Library.shared.reload()
        return .result(dialog: "Added “\(name)”.")
    }
}

struct DayplifyShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(intent: AddDayplifyTask(), phrases: ["Add a task in \(.applicationName)"],
                    shortTitle: "Add a task", systemImageName: "plus.circle")
    }
}
