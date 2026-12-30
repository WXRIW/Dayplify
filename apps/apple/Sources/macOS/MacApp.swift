import SwiftUI
import Carbon.HIToolbox

enum MacLayout {
    static let taskMinimum: CGFloat = 330
    static let inspectorIdeal: CGFloat = 360

    static func fitsInspector(in taskColumn: CGFloat) -> Bool {
        taskColumn >= taskMinimum + inspectorIdeal + 1
    }
}

@main
struct DayplifyDesktop: App {
    @StateObject private var store = Library.shared
    @AppStorage("showMenuBar") private var menuBar = true
    @AppStorage("globalQuickAdd") private var shortcut = false

    var body: some Scene {
        Window("Dayplify", id: "main") {
            WorkspaceView()
                .environmentObject(store)
                .frame(minWidth: 660, minHeight: 460)
                .onAppear { HotKey.shared.setEnabled(shortcut && !store.testing) }
        }
        .defaultSize(width: 1120, height: 720)
        .windowToolbarStyle(.unified(showsTitle: false))
        .commands {
            SidebarCommands()
            CommandGroup(replacing: .newItem) {
                Button(String(localized: "Quick Add…")) { QuickPanel.shared.show() }
                    .keyboardShortcut("n", modifiers: [.command, .option])
            }
        }
        Settings {
            SettingsView(isWindow: true).id(store.core.visitID).environmentObject(store)
                .background(SettingsToolbar())
        }
        .defaultSize(width: 500, height: 610)
        MenuBarExtra("Dayplify", systemImage: "checkmark.circle", isInserted: $menuBar) {
            MenuCommands().environmentObject(store)
        }
    }
}

// The Settings scene overrides SwiftUI's windowToolbarStyle with AppKit's
// preferences layout, which centers the back button below the window title.
private struct SettingsToolbar: NSViewRepresentable {
    final class Anchor: NSView {
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            window?.toolbarStyle = .unified
        }
    }

    func makeNSView(context: Context) -> Anchor { Anchor(frame: .zero) }
    func updateNSView(_ view: Anchor, context: Context) {}
}

// A window-wide SwiftUI toolbar search migrates into the inspector when it opens.
// Use an AppKit search field in the task column while the sidebar is collapsed.
struct TaskSearchField: NSViewRepresentable {
    @Binding var text: String

    final class Coordinator: NSObject, NSSearchFieldDelegate {
        var text: Binding<String>
        init(_ text: Binding<String>) { self.text = text }

        func controlTextDidChange(_ change: Notification) {
            if let field = change.object as? NSSearchField {
                text.wrappedValue = field.stringValue
            }
        }
    }

    func makeCoordinator() -> Coordinator { Coordinator($text) }

    func makeNSView(context: Context) -> NSSearchField {
        let field = NSSearchField()
        let prompt = String(localized: "Search tasks")
        field.placeholderString = prompt
        field.setAccessibilityLabel(prompt)
        field.delegate = context.coordinator
        return field
    }

    func updateNSView(_ field: NSSearchField, context: Context) {
        context.coordinator.text = $text
        if field.stringValue != text { field.stringValue = text }
    }
}

private struct MenuCommands: View {
    @EnvironmentObject private var store: Library
    @Environment(\.openWindow) private var openWindow
    var body: some View {
        Button(String(localized: "Quick Add…")) { QuickPanel.shared.show() }
        Button(String(localized: "Open Dayplify")) {
            openWindow(id: "main")
            NSApp.activate(ignoringOtherApps: true)
        }
        let today = store.data.items(in: .today, today: store.today).filter { !$0.done }
        if !today.isEmpty {
            Divider()
            Text(String(localized: "My Day (\(today.count.formatted()))"))
            ForEach(today.prefix(6)) { item in
                Toggle(item.title, isOn: Binding(get: { item.done },
                    set: { store.apply(item, ["done": .flag($0)]) }))
            }
        }
        Divider()
        Button(String(localized: "Quit Dayplify")) { NSApp.terminate(nil) }
    }
}

struct MacOptions: View {
    @AppStorage("showMenuBar") private var menuBar = true
    @AppStorage("globalQuickAdd") private var shortcut = false
    @ObservedObject private var hotKey = HotKey.shared
    var body: some View {
        Section(String(localized: "Shortcuts")) {
            Toggle(isOn: $menuBar) {
                SettingsLabel(title: String(localized: "Show Dayplify in the menu bar"), symbol: "menubar.rectangle", color: .blue)
            }
            Toggle(isOn: $shortcut) {
                SettingsLabel(title: String(localized: "Global Quick Add (⌃⌥N)"), symbol: "keyboard", color: .purple)
            }
            .onChange(of: shortcut) { hotKey.setEnabled($0) }
            if let issue = hotKey.issue { Text(issue).foregroundStyle(.orange) }
        }
    }
}

@MainActor private final class HotKey: ObservableObject {
    static let shared = HotKey()
    private var reference: EventHotKeyRef?
    private var handler: EventHandlerRef?
    @Published private(set) var issue: String?

    func setEnabled(_ enabled: Bool) {
        issue = nil
        if let reference {
            UnregisterEventHotKey(reference)
            self.reference = nil
        }
        guard enabled else { return }
        if handler == nil {
            var type = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
            let status = InstallEventHandler(GetApplicationEventTarget(), { _, event, _ in
                var value = EventHotKeyID()
                guard let event, GetEventParameter(event, EventParamName(kEventParamDirectObject),
                    EventParamType(typeEventHotKeyID), nil, MemoryLayout<EventHotKeyID>.size, nil, &value) == noErr,
                    value.signature == 0x44504C59, value.id == 1 else { return OSStatus(eventNotHandledErr) }
                Task { @MainActor in QuickPanel.shared.show() }
                return noErr
            }, 1, &type, nil, &handler)
            guard status == noErr else { issue = String(localized: "Could not register the shortcut."); return }
        }
        let id = EventHotKeyID(signature: 0x44504C59, id: 1)
        let status = RegisterEventHotKey(UInt32(kVK_ANSI_N), UInt32(controlKey | optionKey),
                                         id, GetApplicationEventTarget(), 0, &reference)
        if status != noErr { issue = String(localized: "This shortcut may already be in use by another app.") }
    }
}

@MainActor final class QuickPanel: NSPanel {
    static let shared = QuickPanel(contentRect: NSRect(x: 0, y: 0, width: 400, height: 110),
        styleMask: [.titled, .closable, .nonactivatingPanel], backing: .buffered, defer: false)
    override var canBecomeKey: Bool { true }

    func show() {
        if contentView as? NSHostingView<QuickEntry> == nil {
            title = String(localized: "Add to My Day")
            level = .floating
            isReleasedWhenClosed = false
            collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
            contentView = NSHostingView(rootView: QuickEntry(panel: self))
        }
        center()
        makeKeyAndOrderFront(nil)
    }

    override func cancelOperation(_ sender: Any?) { orderOut(nil) }

    func reset() {
        orderOut(nil)
        contentView = nil
    }
}

private struct QuickEntry: View {
    unowned let panel: NSPanel
    @State private var title = ""
    @State private var busy = false
    @State private var error: String?
    @FocusState private var focused: Bool

    @ViewBuilder private var titleField: some View {
        let field = TextField(String(localized: "Task name"), text: $title)
            .focused($focused)
            .onSubmit(save)
            .disabled(busy)
        if #available(macOS 26, *) {
            field.textFieldStyle(.plain)
                .font(.title3)
                .padding(.horizontal, 14)
                .frame(minHeight: 38)
                .background(Color(nsColor: .controlBackgroundColor), in: Capsule())
                .overlay {
                    Capsule().strokeBorder(focused ? Color.accentColor : Color(nsColor: .separatorColor),
                                           lineWidth: focused ? 2 : 1)
                        .allowsHitTesting(false)
                }
        } else {
            field.textFieldStyle(.roundedBorder)
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            titleField
            let actions = HStack {
                Button(String(localized: "Cancel"), role: .cancel) { panel.orderOut(nil) }
                    .keyboardShortcut(.cancelAction)
                Button(String(localized: "Add"), action: save)
                    .keyboardShortcut(.defaultAction)
                    .disabled(busy || title.trimmed.isEmpty)
            }
            .frame(maxWidth: .infinity, alignment: .trailing)
            if #available(macOS 26, *) {
                actions.controlSize(.large).buttonBorderShape(.capsule)
            } else {
                actions
            }
        }
        .padding(20)
        .frame(width: 400)
        .problem($error)
        .onAppear { focused = true }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didBecomeKeyNotification, object: panel)) { _ in
            focused = true
        }
    }

    private func save() {
        guard !busy, !title.trimmed.isEmpty else { return }
        busy = true
        let core = Library.shared.core
        Task { [title] in
            defer { busy = false }
            do {
                guard core.visitID == Library.shared.core.visitID else { return }
                try await core.capture(title: title, today: true)
                guard core.visitID == Library.shared.core.visitID else { return }
                await Library.shared.reload()
                guard core.visitID == Library.shared.core.visitID else { return }
                self.title = ""
                error = nil
                panel.orderOut(nil)
            } catch { self.error = error.localizedDescription }
        }
    }
}
