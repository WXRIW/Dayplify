import Foundation
import DayplifyCore

struct DayplifyError: LocalizedError, Sendable {
    let message: String
    init(_ message: String) { self.message = message }
    var errorDescription: String? { message }
}

struct WorkspaceUnavailable: LocalizedError, Sendable {
    var errorDescription: String? {
        String(localized: "This library is missing or belongs to another account. Check the local files or sign in again.")
    }
}

struct Login: Codable, Identifiable, Sendable, Equatable {
    let url: String
    let token: String
    let username: String
    let account_id: UUID
    let profile: String

    var id: String { profile }

    var securityURL: URL? {
        guard var base = URLComponents(string: url), let host = base.host?.lowercased(), !host.isEmpty,
              base.user == nil, base.password == nil, base.query == nil, base.fragment == nil else { return nil }
        let local = ["localhost", "127.0.0.1", "[::1]", "::1"].contains(host)
        guard base.scheme == "https" || (base.scheme == "http" && local) else { return nil }
        var path = base.percentEncodedPath
        while path.hasSuffix("/") { path.removeLast() }
        base.percentEncodedPath = path + "/account/"
        return base.url
    }
}

// Only the selected directory name and visit ID are shared with extensions.
// Credentials stay in the main app's Keychain.
struct Workspaces: Sendable {
    static let offline = "Offline"
    static let initialVisit = UUID(uuidString: "00000000-0000-0000-0000-000000000000")!
    let base: URL
    var profiles: URL { base.appendingPathComponent("Profiles", isDirectory: true) }
    private var selection: URL { base.appendingPathComponent("active-workspace") }

    static var shared: Workspaces {
        get throws {
            #if os(iOS)
            guard let group = Bundle.main.object(forInfoDictionaryKey: "DayplifyAppGroup") as? String,
                  let container = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group)
            else { throw DayplifyError(String(localized: "Cannot open the shared workspace. Check App Group signing.")) }
            return Self(base: container.appendingPathComponent("Library/Application Support", isDirectory: true))
            #else
            return Self(base: URL.applicationSupportDirectory.appendingPathComponent("Dayplify", isDirectory: true))
            #endif
        }
    }

    static func validate(_ profile: String) throws {
        guard profile.utf8.count == 64,
              profile.utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) }) else {
            throw DayplifyError(String(localized: "Could not read the sync settings."))
        }
    }

    func folder(for name: String) throws -> URL {
        if name == Self.offline { return base.appendingPathComponent(name, isDirectory: true) }
        try Self.validate(name)
        return profiles.appendingPathComponent(name, isDirectory: true)
    }

    func current() throws -> (name: String, visitID: UUID) {
        do {
            let fields = try String(contentsOf: selection, encoding: .utf8).components(separatedBy: "\n")
            let name = fields[0]
            _ = try folder(for: name)
            // Older releases stored just the folder name. Keep their identity
            // stable across restarts until the next explicit account switch.
            if fields.count == 1 { return (name, Self.initialVisit) }
            guard fields.count == 2, let visitID = UUID(uuidString: fields[1]) else {
                throw DayplifyError(String(localized: "Could not read the sync settings."))
            }
            return (name, visitID)
        } catch CocoaError.fileReadNoSuchFile {
            return (Self.offline, Self.initialVisit)
        }
    }

    func selected() throws -> String { try current().name }

    func select(_ name: String, visitID: UUID = UUID()) throws {
        _ = try folder(for: name)
        try FileManager.default.createDirectory(at: base, withIntermediateDirectories: true)
        try (name + "\n" + visitID.uuidString).write(to: selection, atomically: true, encoding: .utf8)
    }

    func core(for name: String, visitID: UUID = UUID()) throws -> Core {
        Core(root: try folder(for: name), workspace: name, visitID: visitID)
    }

    func activeCore() throws -> Core {
        let active = try current()
        return Core(root: try folder(for: active.name), workspace: active.name, visitID: active.visitID, selection: self)
    }

    func isCurrent(_ core: Core) throws -> Bool {
        let active = try current()
        let root = try folder(for: active.name)
        return core.visitID == active.visitID && core.root == root && core.workspace == active.name
    }
}

struct ImportReport: Decodable, Sendable {
    struct Summary: Decodable, Sendable {
        let lists, tasks, completed, steps, attachments, skipped: Int
        let backfilled: Int?
        var hasChanges: Bool { lists + tasks + (backfilled ?? 0) > 0 }
        let warnings: [String: Int]
    }
    let proof: String
    let summary: Summary
}

struct MicrosoftSession: Decodable, Sendable {
    let session: String
    let url: URL
}

struct MicrosoftList: Decodable, Identifiable, Sendable {
    let id, name: String
    let shared: Bool
}

struct Core: Sendable {
    private struct Request: Encodable, Sendable {
        var op: String
        var language = Bundle.main.preferredLocalizations.first ?? "en"
        var root: String?
        var workspace: String?
        var id: String?
        var kind: String?
        var changes: Changes?
        var expected: [String: String]?
        var path: String?
        var hash: String?
        var url: String?
        var token: String?
        var username: String?
        var password: String?
        var proof: String?
        var session: String?
        var callback: String?
        var ids: [String]?
        var attachments: Bool?
    }

    private struct Response<T: Decodable>: Decodable {
        let data: T?
        let error: String?
        let error_code: String?
    }

    private struct Identity: Decodable { let id: String }
    private struct Stored: Decodable { let hash: String }
    private struct Receipt: Decodable { let received, sent: Int }
    private struct MicrosoftLists: Decodable { let lists: [MicrosoftList] }

    private static let local = DispatchQueue(label: "Dayplify.local", qos: .userInitiated)
    private static let network = DispatchQueue(label: "Dayplify.remote", qos: .utility, attributes: .concurrent)
    let root: URL?
    let workspace: String?
    let visitID: UUID?
    private let selection: Workspaces?

    // Authentication uses the parent Profiles folder. Only database operations
    // and extension requests carry the expected workspace, including Offline.
    init(root: URL?, workspace: String? = nil, visitID: UUID = UUID(), selection: Workspaces? = nil) {
        self.root = root
        self.workspace = workspace
        self.visitID = workspace == nil ? nil : visitID
        self.selection = selection
    }

    private func call<T: Decodable & Sendable>(_ input: Request, remote: Bool = false) async throws -> T {
        guard let root else { throw DayplifyError(String(localized: "Cannot open the shared workspace. Check App Group signing.")) }
        return try await withCheckedThrowingContinuation { continuation in
            (remote ? Self.network : Self.local).async {
                do {
                    // A share sheet or widget may have waited in the queue
                    // while the app switched away and back to the same profile.
                    if let selection = self.selection, try !selection.isCurrent(self) {
                        throw DayplifyError(String(localized: "The workspace changed. Try again."))
                    }
                    var request = input
                    request.root = root.path
                    request.workspace = self.workspace
                    let data = try JSONEncoder().encode(request)
                    let pointer = String(decoding: data, as: UTF8.self).withCString { dayplify_call($0) }
                    guard let pointer else { throw DayplifyError(String(localized: "The local core did not return a response.")) }
                    defer { dayplify_free(pointer) }
                    let bytes = Data(bytes: pointer, count: strlen(pointer))
                    let result = try JSONDecoder().decode(Response<T>.self, from: bytes)
                    if result.error_code == "invalid_workspace" { throw WorkspaceUnavailable() }
                    guard let value = result.data else {
                        throw DayplifyError(result.error ?? String(localized: "Could not read local data."))
                    }
                    continuation.resume(returning: value)
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    func snapshot(for login: Login? = nil) async throws -> Snapshot {
        var snapshot: Snapshot = try await call(Request(op: "snapshot"))
        if let login, snapshot.server != login.url || snapshot.instance != login.account_id.uuidString.lowercased() {
            throw WorkspaceUnavailable()
        }
        if let visitID { snapshot.assign(to: visitID) }
        return snapshot
    }

    @discardableResult
    func edit(_ item: Item? = nil, _ changes: Changes, kind: ItemKind = .task) async throws -> String {
        if let item, item.visitID != visitID { throw CancellationError() }
        let observed = item.map { $0.heads.filter { changes[$0.key] != nil } }
        let result: Identity = try await call(Request(op: "edit", id: item?.id,
            kind: kind.rawValue, changes: changes, expected: observed))
        return result.id
    }

    func attach(to item: Item, url: URL) async throws {
        guard item.visitID == visitID else { throw CancellationError() }
        let access = url.startAccessingSecurityScopedResource()
        defer { if access { url.stopAccessingSecurityScopedResource() } }
        let _: Stored = try await call(Request(op: "attach", id: item.id, path: url.path))
    }

    func export(_ file: Attachment, to url: URL, login: Login?) async throws {
        let _: Bool = try await call(Request(op: "export", path: url.path, hash: file.hash,
            url: login?.url, token: login?.token), remote: true)
    }

    func importGraph(_ url: URL, proof: String? = nil) async throws -> ImportReport {
        let access = url.startAccessingSecurityScopedResource()
        defer { if access { url.stopAccessingSecurityScopedResource() } }
        return try await call(Request(op: proof == nil ? "preview_import" : "confirm_import",
                                      path: url.path, proof: proof))
    }

    func startMicrosoftImport() async throws -> MicrosoftSession {
        // A new sign-in invalidates any old session for the same workspace.
        // Prepare the local PKCE state in order, even after a quick cancel/retry.
        try Task.checkCancellation()
        return try await call(Request(op: "ms_todo_start"))
    }

    func microsoftLists(session: String, callback: URL) async throws -> [MicrosoftList] {
        let result: MicrosoftLists = try await call(Request(op: "ms_todo_lists", session: session,
            callback: callback.absoluteString), remote: true)
        return result.lists
    }

    func previewMicrosoftImport(session: String, ids: [String], attachments: Bool) async throws -> ImportReport {
        try await call(Request(op: "ms_todo_preview", session: session, ids: ids,
            attachments: attachments), remote: true)
    }

    func microsoftImportData(session: String, proof: String) async throws -> Data {
        // The native exporter writes only the selected Graph snapshot. Release the
        // temporary file before presenting the system save panel, even on failure.
        let file = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".json")
        defer { try? FileManager.default.removeItem(at: file) }
        try Task.checkCancellation()
        let _: Bool = try await call(Request(op: "ms_todo_export", path: file.path, proof: proof, session: session))
        try Task.checkCancellation()
        return try Data(contentsOf: file, options: .mappedIfSafe)
    }

    func confirmMicrosoftImport(session: String, proof: String) async throws -> ImportReport {
        try await call(Request(op: "ms_todo_confirm", proof: proof, session: session))
    }

    func cancelMicrosoftImport(session: String) async {
        // This must be able to interrupt a request already running on another worker.
        let _: Bool? = try? await call(Request(op: "ms_todo_cancel", session: session), remote: true)
    }

    func authenticate(url: String, username: String, password: String, register: Bool) async throws -> Login {
        let login: Login = try await call(Request(op: register ? "register" : "login", url: url.trimmed,
            username: username.trimmed, password: password), remote: true)
        try Workspaces.validate(login.profile)
        return login
    }

    func logout(_ login: Login) async throws {
        let _: Bool = try await call(Request(op: "logout", url: login.url, token: login.token), remote: true)
    }

    func sync(_ login: Login) async throws {
        let _: Receipt = try await call(Request(op: "sync", url: login.url, token: login.token), remote: true)
    }
}
