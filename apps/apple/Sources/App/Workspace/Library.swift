import SwiftUI
#if os(iOS)
import WidgetKit
#endif

extension Snapshot {
    func syncStatus(lastSync: Date?) -> String {
        if waiting > 0 { return String(localized: "Waiting for recovery: \(waiting.formatted())") }
        if pending > 0 { return String(localized: "Pending changes: \(pending.formatted())") }
        return lastSync == nil ? String(localized: "Waiting to sync") : String(localized: "Synced")
    }
}

@MainActor
final class Library: ObservableObject {
    static let shared = Library()
    private(set) var core = Core(root: nil)
    let testing: Bool
    @Published private(set) var data = Snapshot()
    @Published private(set) var today = Dates.day()
    @Published private(set) var ready = false
    @Published private(set) var syncing = false
    @Published private(set) var login: Login?
    @Published private(set) var accounts: [Login] = []
    @Published private(set) var changingAccounts = false
    @Published private(set) var importing = false
    @Published private(set) var accountIssue: String?
    @Published private(set) var lastSync: Date?
    @Published private(set) var syncIssue: String?
    @Published private(set) var reminderIssue: String?
    @Published var openTask: String?
    @Published var issue: String?

    var connected: Bool { login != nil }
    var workspace: String { login?.profile ?? Workspaces.offline }
    private var lastAttempt = Date.distantPast
    private var generation = 0
    private var session = 0
    private var syncingProfiles = Set<String>()

    private init() {
        #if DEBUG
        if ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] != nil &&
            ProcessInfo.processInfo.environment["DAYPLIFY_TEST_RUN"] == nil {
            testing = true
            core = Core(root: (try? Workspaces.shared)?.base
                .appendingPathComponent("Tests/" + UUID().uuidString))
            return
        }
        if let run = ProcessInfo.processInfo.environment["DAYPLIFY_TEST_RUN"],
           let id = UUID(uuidString: run) {
            testing = true
            core = Core(root: (try? Workspaces.shared)?.base
                .appendingPathComponent("Tests/" + id.uuidString))
            return
        }
        #endif
        testing = false
        // Shortcuts and the menu bar can run before a window appears.
        restore()
        Reminders.shared.install()
    }

    private func restore() {
        do {
            let spaces = try Workspaces.shared
            let selected = try spaces.current()
            accounts = try Credentials.read()
            login = accounts.first { $0.profile == selected.name }
            let visitID = selected.name == workspace ? selected.visitID : UUID()
            if selected.name != workspace { try spaces.select(workspace, visitID: visitID) }
            core = try spaces.core(for: workspace, visitID: visitID)
            accountIssue = nil
        } catch {
            accountIssue = error.localizedDescription
        }
    }

    var status: String {
        if syncing { return String(localized: "Syncing…") }
        if syncIssue != nil { return String(localized: "Sync needs attention") }
        guard connected else { return String(localized: "On this device only") }
        return data.syncStatus(lastSync: lastSync)
    }

    func activate() async {
        if !testing && core.root == nil { restore() }
        guard core.root != nil else { issue = accountIssue; return }
        await reload(reschedule: true)
        await syncIfNeeded(force: true)
    }

    func monitor() async {
        await activate()
        while !Task.isCancelled {
            do { try await Task.sleep(for: .seconds(20)) } catch { return }
            await reload(reschedule: false)
            await syncIfNeeded()
        }
    }

    func reload(reschedule: Bool = true) async {
        guard core.root != nil else { return }
        generation += 1
        let revision = generation
        do {
            let snapshot = try await core.snapshot(for: login)
            guard generation == revision else { return }
            publish(snapshot, reschedule: reschedule)
        } catch {
            guard generation == revision else { return }
            // A corrupt database can fail before its binding can be checked.
            // Keep the last usable snapshot on transient refresh errors.
            guard error is WorkspaceUnavailable || (!ready && connected) else {
                issue = error.localizedDescription
                return
            }
            ready = false
            data = Snapshot()
            if accountIssue != error.localizedDescription { issue = error.localizedDescription }
            accountIssue = error.localizedDescription
            if !testing {
                Reminders.shared.clear()
                #if os(iOS)
                WidgetCenter.shared.reloadAllTimelines()
                #endif
            }
            // A missing active profile must not prevent access to local tasks
            // or discard a saved login. Keep an in-progress account change in charge.
            guard connected, !changingAccounts, !importing, !testing else { return }
            changingAccounts = true
            defer { changingAccounts = false }
            do {
                try await open(nil)
                accountIssue = String(localized: "Couldn’t open your account. Using the local workspace. \(error.localizedDescription)")
                issue = accountIssue
            } catch { issue = error.localizedDescription }
        }
    }

    private func publish(_ snapshot: Snapshot, reschedule: Bool) {
        let changed = !ready || snapshot != data
        if changed { data = snapshot }
        if today != Dates.day() { today = Dates.day() }
        if !ready { ready = true }
        if !testing && (changed || reschedule || Reminders.shared.needsRefill) {
            Reminders.shared.reconcile(data, workspace: workspace) { [weak self] in self?.reminderIssue = $0 }
            #if os(iOS)
            if changed { WidgetCenter.shared.reloadAllTimelines() }
            #endif
        }
    }

    @discardableResult
    func edit(_ item: Item? = nil, _ changes: Changes, kind: ItemKind = .task) async throws -> String {
        let revision = session
        let id = try await core.edit(item, changes, kind: kind)
        guard revision == session else { throw CancellationError() }
        await reload()
        guard revision == session else { throw CancellationError() }
        return id
    }

    func apply(_ item: Item, _ changes: Changes, kind: ItemKind = .task) {
        guard item.visitID == core.visitID else { return }
        let revision = session
        Task {
            guard revision == session else { return }
            do { try await edit(item, changes, kind: kind) }
            catch {
                guard revision == session else { return }
                issue = error.localizedDescription
                await reload()
            }
        }
    }

    // All windows share a workspace. Pin it from sign-in/file selection through confirmation.
    func beginImport() -> Core? {
        guard ready, !changingAccounts, !importing else { return nil }
        importing = true
        return core
    }

    func endImport() { importing = false }

    func authenticate(url: String, username: String, password: String, register: Bool) async throws {
        guard !changingAccounts, !importing, !testing else { return }
        changingAccounts = true
        defer { changingAccounts = false }
        let auth = Core(root: try Workspaces.shared.profiles)
        let credentials = try await auth.authenticate(url: url, username: username, password: password, register: register)
        let previous = accounts.first { $0.profile == credentials.profile }
        do {
            try await open(credentials, savingLogin: true)
        } catch {
            Task { try? await auth.logout(credentials) }
            throw error
        }
        if let previous, previous.token != credentials.token {
            Task { try? await auth.logout(previous) }
        }
    }

    func select(_ name: String) async throws {
        guard !changingAccounts, !importing, !testing, name != workspace else { return }
        let target = accounts.first { $0.profile == name }
        guard target != nil || name == Workspaces.offline else {
            throw DayplifyError(String(localized: "Could not read the sync settings."))
        }
        changingAccounts = true
        defer { changingAccounts = false }
        try await open(target)
    }

    func signOut() async throws {
        guard !changingAccounts, !importing, !testing, let current = login else { return }
        changingAccounts = true
        defer { changingAccounts = false }
        let previous = core
        try await open(nil, forgetting: current)
        do { try await previous.logout(current) }
        catch { accountIssue = String(localized: "Signed out on this device. The server session could not be revoked.") }
    }

    private func open(_ target: Login?, savingLogin: Bool = false, forgetting old: Login? = nil) async throws {
        let spaces = try Workspaces.shared
        let name = target?.profile ?? Workspaces.offline
        // Renewing the same login preserves open drafts. Leaving and returning
        // creates a new visit even if SwiftUI coalesces both account changes.
        let previous = core.visitID ?? Workspaces.initialVisit
        let visitID = name == workspace ? previous : UUID()
        let next = try spaces.core(for: name, visitID: visitID)
        // Validate the destination before making it visible to extensions or
        // replacing any Keychain entry. No suspension between commit and publish.
        let snapshot = try await next.snapshot(for: target)
        try Task.checkCancellation()
        try spaces.select(name, visitID: visitID)
        do {
            if savingLogin, let target {
                try Credentials.save(target)
                accounts.removeAll { $0.profile == target.profile }
                accounts.append(target)
            } else if let old {
                try Credentials.remove(old)
                accounts.removeAll { $0.profile == old.profile }
            }
        } catch {
            try spaces.select(workspace, visitID: previous)
            throw error
        }
        session += 1
        generation += 1
        core = next
        login = target
        syncing = syncingProfiles.contains(name)
        lastAttempt = .distantPast
        lastSync = nil
        syncIssue = nil
        reminderIssue = nil
        accountIssue = nil
        issue = nil
        openTask = nil
        Reminders.shared.clear()
        #if os(macOS)
        QuickPanel.shared.reset()
        #endif
        ready = false
        publish(snapshot, reschedule: true)
        if target != nil {
            let revision = session
            Task { if revision == session { await syncIfNeeded(force: true) } }
        }
    }

    func syncIfNeeded(force: Bool = false) async {
        guard let login, !syncing, ready, data.server != nil else { return }
        guard force || Date.now.timeIntervalSince(lastAttempt) >= 15 else { return }
        // A request from an earlier visit may still own this database. Other
        // profiles can sync immediately, this one resumes when the request ends.
        guard syncingProfiles.insert(login.profile).inserted else { return }
        let revision = session
        syncing = true
        defer {
            syncingProfiles.remove(login.profile)
            if revision == session {
                syncing = false
            } else if workspace == login.profile {
                syncing = false
                let current = session
                Task {
                    guard current == session else { return }
                    await reload()
                    guard current == session else { return }
                    await syncIfNeeded(force: true)
                }
            }
        }
        lastAttempt = .now
        do {
            try await core.sync(login)
            guard revision == session else { return }
            lastSync = .now
            syncIssue = nil
        } catch {
            guard revision == session else { return }
            syncIssue = String(localized: "Local changes were kept. \(error.localizedDescription)")
        }
        await reload()
    }

    func fileData(_ attachment: Attachment) async throws -> Data {
        let revision = session
        // The file may have been restored or removed since the last snapshot.
        // The core verifies its contents and only downloads when signed in.
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: url) }
        try await core.export(attachment, to: url, login: login)
        guard revision == session else { throw CancellationError() }
        await reload()
        let bytes = try await Task.detached { try Data(contentsOf: url) }.value
        guard revision == session else { throw CancellationError() }
        return bytes
    }
}

extension View {
    func problem(_ message: Binding<String?>) -> some View {
        alert("Dayplify", isPresented: Binding(get: { message.wrappedValue != nil },
            set: { if !$0 { message.wrappedValue = nil } })) {
            Button(String(localized: "OK"), role: .cancel) { message.wrappedValue = nil }
        } message: {
            Text(message.wrappedValue ?? "")
        }
    }
}
