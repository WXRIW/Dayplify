import AuthenticationServices
import SwiftUI

// Keep the presenting window tied to this settings view, including on iPad.
// App extensions do not compile this file.
#if os(iOS)
typealias ImportView = UIView
struct ImportWindow: UIViewRepresentable {
    let flow: TodoImport
    func makeUIView(context: Context) -> UIView { UIView() }
    func updateUIView(_ view: UIView, context: Context) { flow.view = view }
}
#else
typealias ImportView = NSView
struct ImportWindow: NSViewRepresentable {
    let flow: TodoImport
    func makeNSView(context: Context) -> NSView { NSView() }
    func updateNSView(_ view: NSView, context: Context) { flow.view = view }
}
#endif

@MainActor
final class MicrosoftAuthorization: NSObject, ASWebAuthenticationPresentationContextProviding {
    private static let scheme = "msauth.com.wxriw.dayplify"
    private let window: ASPresentationAnchor
    private var browser: ASWebAuthenticationSession?
    private var pending: CheckedContinuation<URL, Error>?

    init(window: ASPresentationAnchor) { self.window = window }

    func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor { window }

    static func accepts(_ url: URL) -> Bool {
        url.scheme?.lowercased() == scheme && url.host?.lowercased() == "auth" &&
            url.user == nil && url.password == nil && url.port == nil && url.path.isEmpty && url.fragment == nil
    }

    func signIn(at url: URL) async throws -> URL {
        let failed = DayplifyError(String(localized: "Microsoft sign-in failed. Please try again."))
        guard url.scheme == "https", url.host == "login.microsoftonline.com",
              url.user == nil, url.password == nil, url.port == nil else { throw failed }
        return try await withCheckedThrowingContinuation { continuation in
            pending = continuation
            let session = ASWebAuthenticationSession(url: url, callbackURLScheme: Self.scheme) { [weak self] url, error in
                let cancelled = (error as? ASWebAuthenticationSessionError)?.code == .canceledLogin
                let succeeded = error == nil
                Task { @MainActor in
                    if cancelled {
                        self?.finish(.failure(CancellationError()))
                    } else if succeeded, let url, Self.accepts(url) {
                        self?.finish(.success(url))
                    } else {
                        // Authentication errors can include the callback URL.
                        self?.finish(.failure(failed))
                    }
                }
            }
            browser = session
            session.presentationContextProvider = self
            session.prefersEphemeralWebBrowserSession = true
            if !session.start() { finish(.failure(failed)) }
        }
    }

    func cancel() {
        browser?.cancel()
        finish(.failure(CancellationError()))
    }

    private func finish(_ result: Result<URL, Error>) {
        let continuation = pending
        pending = nil
        browser = nil
        continuation?.resume(with: result)
    }
}

struct MicrosoftSelection {
    let lists: [MicrosoftList]
    var selected: Set<String>
    var attachments = true

    init(_ lists: [MicrosoftList] = []) {
        self.lists = lists
        selected = Set(lists.map(\.id))
    }

    var allSelected: Bool {
        get { !lists.isEmpty && selected.count == lists.count }
        set { selected = newValue ? Set(lists.map(\.id)) : [] }
    }

    var ids: [String] { lists.map(\.id).filter(selected.contains) }
}

extension ImportReport.Summary {
    var completionMessage: String {
        let added = String(localized: "Lists imported: \(lists.formatted())\nTasks imported: \(tasks.formatted())")
        guard let count = backfilled, count > 0 else { return added }
        let saved = String(localized: "Source records added: \(count.formatted())")
        return lists + tasks == 0 ? saved : added + "\n" + saved
    }
}

enum MicrosoftSignInResult {
    case granted
    case empty
    case incomplete(String)

    var title: String {
        if case .incomplete = self { return String(localized: "Sign-in incomplete") }
        return String(localized: "Access granted")
    }

    var detail: String {
        switch self {
        case .granted: String(localized: "Choose which Microsoft To Do lists to import.")
        case .empty: String(localized: "No Microsoft To Do lists were found.")
        case .incomplete(let message): message
        }
    }

    var actionTitle: String {
        if case .granted = self { return String(localized: "Choose Lists") }
        return String(localized: "Sign In Again")
    }
}

struct MicrosoftSignInPage: View {
    let result: MicrosoftSignInResult
    let busy: Bool
    let proceed: () -> Void
    let close: () -> Void
    @Environment(\.colorScheme) private var scheme
    @ScaledMetric(relativeTo: .title) private var titleSize: CGFloat = 26
    @ScaledMetric(relativeTo: .body) private var bodySize: CGFloat = 16

    static func background(for scheme: ColorScheme) -> Color {
        scheme == .dark ? Color(red: 0.094, green: 0.098, blue: 0.11) : .white
    }

    private var incomplete: Bool {
        if case .incomplete = result { return true }
        return false
    }

    private var symbolColor: Color {
        if incomplete {
            return scheme == .dark ? Color(red: 1, green: 0.75, blue: 0.42) : Color(red: 0.68, green: 0.38, blue: 0)
        }
        return scheme == .dark ? Color(red: 0.52, green: 0.69, blue: 1) : Color(red: 0.16, green: 0.38, blue: 0.86)
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 7) {
                Image("DayplifyMark").renderingMode(.original).resizable().scaledToFit()
                    .frame(width: 27, height: 27).accessibilityHidden(true)
                Text(verbatim: "Dayplify").font(.system(size: 18, weight: .semibold))
                Spacer(minLength: 8)
                Button(action: close) {
                    Image(systemName: "xmark").font(.system(size: 16, weight: .medium))
                        .frame(width: 44, height: 44).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(String(localized: "Close"))
                .accessibilityIdentifier("microsoft-result-close")
            }
            .padding(.leading, 20).padding(.trailing, 8).padding(.top, 8)
            Spacer(minLength: 24)
            VStack(spacing: 0) {
                Image(systemName: incomplete ? "exclamationmark.circle" : "checkmark.circle")
                    .font(.system(size: 46, weight: .regular))
                    .foregroundStyle(symbolColor).accessibilityHidden(true)
                Text(result.title).font(.system(size: titleSize, weight: .semibold))
                    .accessibilityAddTraits(.isHeader)
                    .accessibilityIdentifier("microsoft-result-title")
                    .padding(.top, 18)
                Text(result.detail).font(.system(size: bodySize))
                    .foregroundStyle(.secondary).padding(.top, 8)
                Button(action: proceed) {
                    Text(result.actionTitle)
                        .font(.system(size: bodySize, weight: .medium))
                        .padding(.horizontal, 24).padding(.vertical, 10)
                        .frame(minWidth: 132, minHeight: 44).foregroundStyle(.white)
                        .background(Color(red: 0.157, green: 0.373, blue: 0.863),
                                    in: RoundedRectangle(cornerRadius: 8))
                }
                .buttonStyle(.plain)
                .disabled(busy).opacity(busy ? 0.55 : 1)
                .accessibilityIdentifier("microsoft-result-continue")
                .padding(.top, 28)
            }
            .multilineTextAlignment(.center)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: 512).padding(.horizontal, 24)
            Spacer(minLength: 24)
        }
        .padding(.bottom, 52)
        .frame(maxWidth: .infinity)
    }
}

@MainActor
final class TodoImport: ObservableObject {
    enum Phase {
        case idle, signingIn, loadingLists, choosingLists, reading
        case authorization(MicrosoftSignInResult)
        case preview(ImportReport)
        case confirming
    }

    @Published private(set) var phase: Phase = .idle
    @Published var selection = MicrosoftSelection()
    @Published private(set) var status: String?
    @Published var error: String?
    @Published private(set) var preparingExport = false
    @Published var exportDocument: FileCopy?
    @Published private(set) var savedFilename: String?
    weak var view: ImportView?
    private var target: (store: Library, core: Core)?
    private var login: MicrosoftAuthorization?
    private var task: Task<Void, Never>?
    private var session: String?
    private(set) var file: URL?

    var active: Bool { target != nil }
    var exporting: Bool { preparingExport || exportDocument != nil }
    var signInResult: MicrosoftSignInResult? {
        if case .authorization(let result) = phase { return result }
        return nil
    }
    var canCancel: Bool {
        if case .confirming = phase { return false }
        return active
    }

    private func begin(_ store: Library) -> Core? {
        guard !active, let core = store.beginImport() else { return nil }
        target = (store, core)
        status = nil
        error = nil
        return core
    }

    func signIn(_ store: Library) {
        guard let window = view?.window else {
            phase = .authorization(.incomplete(String(localized: "Microsoft sign-in failed. Please try again.")))
            return
        }
        guard let core = begin(store) else { return }
        phase = .signingIn
        task = Task {
            do {
                let start = try await core.startMicrosoftImport()
                guard !Task.isCancelled else {
                    await core.cancelMicrosoftImport(session: start.session)
                    return
                }
                session = start.session
                let auth = MicrosoftAuthorization(window: window)
                login = auth
                let callback = try await auth.signIn(at: start.url)
                try Task.checkCancellation()
                login = nil
                phase = .loadingLists
                let available = try await core.microsoftLists(session: start.session, callback: callback)
                try Task.checkCancellation()
                guard !available.isEmpty else {
                    finish()
                    phase = .authorization(.empty)
                    return
                }
                selection = MicrosoftSelection(available)
                phase = .authorization(.granted)
            } catch {
                // Closing the system sign-in window is separate from cancelling
                // this whole import. A cancelled worker must not reopen the UI.
                guard !Task.isCancelled else { return }
                finish()
                let message = error is CancellationError
                    ? String(localized: "Sign in again to continue importing from Microsoft To Do.")
                    : (error as? DayplifyError)?.localizedDescription
                        ?? String(localized: "Microsoft sign-in failed. Please try again.")
                phase = .authorization(.incomplete(message))
            }
        }
    }

    func continueAfterSignIn(_ store: Library) {
        switch signInResult {
        case .granted:
            guard active, session != nil else { return }
            phase = .choosingLists
        case .incomplete, .empty: signIn(store)
        case nil: break
        }
    }

    func previewLists() {
        guard case .choosingLists = phase, let session, let target, !selection.selected.isEmpty else { return }
        let ids = selection.ids
        let includeFiles = selection.attachments
        phase = .reading
        task = Task {
            do {
                try Task.checkCancellation()
                let report = try await target.core.previewMicrosoftImport(session: session,
                    ids: ids, attachments: includeFiles)
                try Task.checkCancellation()
                phase = .preview(report)
            } catch {
                guard !Task.isCancelled else { return }
                // Let the user retry with fewer lists or without attachments.
                phase = .choosingLists
                self.error = error.localizedDescription
            }
        }
    }

    func prepareExport() {
        guard case .preview(let preview) = phase, let session, let target, !exporting else { return }
        // A preview with no new items still contains the complete selection.
        preparingExport = true
        savedFilename = nil
        task = Task {
            do {
                let data = try await target.core.microsoftImportData(session: session, proof: preview.proof)
                try Task.checkCancellation()
                exportDocument = FileCopy(data: data)
            } catch {
                guard !Task.isCancelled else { return }
                self.error = error.localizedDescription
            }
            preparingExport = false
        }
    }

    func exportFinished(_ result: Result<URL, Error>) {
        guard case .preview = phase, session != nil else { return }
        switch result {
        case .success(let url): savedFilename = url.lastPathComponent
        case .failure(let error):
            if (error as? CocoaError)?.code != .userCancelled { self.error = error.localizedDescription }
        }
    }

    func reselect() {
        guard case .preview = phase, session != nil, !exporting else { return }
        savedFilename = nil
        phase = .choosingLists
    }

    func previewFile(_ url: URL, in store: Library) {
        guard let core = begin(store) else { return }
        file = url
        phase = .reading
        task = Task {
            do {
                try Task.checkCancellation()
                let report = try await core.importGraph(url)
                try Task.checkCancellation()
                phase = .preview(report)
            } catch { fail(error) }
        }
    }

    func confirm() {
        guard case .preview(let preview) = phase, !exporting, let target, target.store.ready,
              target.store.core.visitID == target.core.visitID,
              preview.summary.hasChanges else { return }
        phase = .confirming
        task = Task {
            do {
                let report: ImportReport
                if let file {
                    report = try await target.core.importGraph(file, proof: preview.proof)
                } else if let session {
                    report = try await target.core.confirmMicrosoftImport(session: session, proof: preview.proof)
                } else { throw CancellationError() }
                await target.store.reload()
                status = report.summary.completionMessage
                finish()
            } catch { fail(error) }
        }
    }

    func cancel() {
        // Confirmation commits locally and must finish even if the window closes.
        if case .confirming = phase { return }
        if !active {
            if signInResult != nil { phase = .idle }
            return
        }
        task?.cancel()
        login?.cancel()
        finish()
    }

    private func fail(_ error: Error) {
        // A cancelled worker may complete after a new sign-in has already started.
        guard !Task.isCancelled else { return }
        if !(error is CancellationError) { self.error = error.localizedDescription }
        finish()
    }

    private func finish() {
        guard let target else { return }
        if let session {
            Task { await target.core.cancelMicrosoftImport(session: session) }
        }
        task = nil
        login = nil
        self.target = nil
        session = nil
        file = nil
        preparingExport = false
        exportDocument = nil
        savedFilename = nil
        selection = MicrosoftSelection()
        phase = .idle
        target.store.endImport()
    }
}
