import SwiftUI
import UniformTypeIdentifiers
import UserNotifications
#if os(iOS)
import UIKit
#else
import AppKit
#endif

// Align the account names with the Add Account row immediately below.
private enum SettingsRow {
    #if os(macOS)
    static let iconWidth: CGFloat = 32
    static let spacing: CGFloat = 10
    #else
    static let iconWidth: CGFloat = 28
    static let spacing: CGFloat = 12
    #endif
}

struct SettingsView: View {
    var isWindow = false
    @EnvironmentObject private var store: Library
    @StateObject private var flow = TodoImport()

    var body: some View {
        NavigationStack {
            Form {
                Section(String(localized: "Accounts & Sync")) {
                    NavigationLink { AccountSettings() } label: { workspaceSummary }
                        .accessibilityIdentifier("settings-accounts")
                    if store.connected {
                        SyncButton()
                    } else {
                        AddAccountLink()
                    }
                }
                .disabled(store.importing || store.changingAccounts)
                ReminderSettings()
                #if os(macOS)
                MacOptions()
                #endif
                Section {
                    NavigationLink {
                        ImportSettings(flow: flow)
                    } label: {
                        SettingsLabel(title: String(localized: "Import from To Do"), symbol: "square.and.arrow.down.fill", color: .indigo)
                    }
                    .accessibilityIdentifier("settings-import")
                    .disabled(!store.ready || store.changingAccounts)
                } footer: {
                    #if os(macOS)
                    AboutSettings().padding(.top, 20)
                    #endif
                }
                #if os(iOS)
                Section {
                    AboutSettings()
                        .listRowInsets(EdgeInsets())
                        .listRowBackground(Color.clear)
                        .listRowSeparator(.hidden)
                }
                #endif
            }
            .formStyle(.grouped)
            .navigationTitle(String(localized: "Settings"))
            .toolbar {
                if !isWindow {
                    SheetCloseAction(identifier: "settings-done", disabled: flow.active)
                }
            }
        }
        .interactiveDismissDisabled(flow.active)
        #if os(macOS)
        // Keep the About and version actions visible at the smallest restored size.
        .frame(minWidth: 460, idealWidth: 500, maxWidth: 680, minHeight: 610)
        #endif
    }

    private var workspaceSummary: some View {
        #if os(macOS)
        let gap = SettingsRow.spacing
        #else
        let gap: CGFloat = 14
        #endif
        return HStack(spacing: gap) {
            ZStack {
                Circle().fill(Color.accentColor.gradient)
                if let login = store.login {
                    Text(login.username.prefix(1).uppercased()).bold()
                } else {
                    Image(systemName: "internaldrive.fill")
                }
            }
            #if os(macOS)
            .font(.system(size: 16)).frame(width: SettingsRow.iconWidth, height: SettingsRow.iconWidth)
            #else
            .font(.system(size: 22)).frame(width: 52, height: 52)
            #endif
            .foregroundStyle(.white).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 4) {
                Text(store.login?.username ?? String(localized: "Offline workspace"))
                    .font(.headline).lineLimit(2)
                if let login = store.login {
                    Text(login.url).font(.caption).foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle)
                        #if os(macOS)
                        .help(login.url)
                        #endif
                }
                HStack(spacing: 5) {
                    if store.accountIssue != nil || store.syncIssue != nil {
                        Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(.orange)
                    } else if store.syncing || store.changingAccounts {
                        ProgressView().controlSize(.small)
                    }
                    Text(store.accountIssue ?? store.status)
                        #if os(macOS)
                        .lineLimit(2)
                        .help(store.accountIssue ?? store.status)
                        #endif
                }
                .font(.subheadline).foregroundStyle(.secondary)
            }
        }
        .padding(.vertical, 6)
        .accessibilityElement(children: .combine)
        .accessibilityHint(Text(String(localized: "Manage account")))
    }
}

private struct AboutSettings: View {
    @State private var copiedAt: Date?
    @State private var error: String?
    #if os(macOS)
    private let markSize: CGFloat = 44
    private let versionHeight: CGFloat = 28
    #else
    private let markSize: CGFloat = 52
    private let versionHeight: CGFloat = 44
    #endif

    private var versionInfo: String? {
        let info = Bundle.main.infoDictionary
        guard let version = info?["CFBundleShortVersionString"] as? String, !version.isEmpty else { return nil }
        let build = info?["CFBundleVersion"] as? String
        #if os(macOS)
        let platform = "macOS"
        #else
        let platform = UIDevice.current.userInterfaceIdiom == .pad ? "iPadOS" : "iOS"
        #endif
        return version + (build.map { " (\($0))" } ?? "") + " · \(platform)"
    }

    var body: some View {
        VStack(spacing: 0) {
            VStack(spacing: 3) {
                Image("DayplifyMark").renderingMode(.original).resizable().scaledToFit()
                    .frame(width: markSize, height: markSize).accessibilityHidden(true)
                Text(verbatim: "Dayplify").font(.title3.weight(.semibold)).foregroundStyle(Color.primary)
                Text(verbatim: "Simplify your day").font(.subheadline).foregroundStyle(Color.secondary)
            }
            .accessibilityElement(children: .combine)
            .accessibilityIdentifier("settings-about")
            if let info = versionInfo { copyButton(info) }
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity)
        .fixedSize(horizontal: false, vertical: true)
        .problem($error)
    }

    private func copyButton(_ info: String) -> some View {
        let version = String(localized: "Version \(info)")
        let title = copiedAt == nil ? String(localized: "Copy Version Info") : String(localized: "Copied")
        let symbol = copiedAt == nil ? "doc.on.doc" : "checkmark"
        return Button { copyVersion(info) } label: {
            HStack(spacing: 6) {
                Text(version).foregroundStyle(Color.secondary)
                Image(systemName: symbol).frame(minWidth: 18).foregroundStyle(Color.accentColor)
            }
            .font(.footnote)
            .frame(minHeight: versionHeight)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(title)
        .accessibilityLabel(title)
        .accessibilityValue(version)
        .accessibilityIdentifier("settings-copy-version")
        .task(id: copiedAt) {
            guard copiedAt != nil else { return }
            do { try await Task.sleep(for: .seconds(2)) } catch { return }
            copiedAt = nil
        }
    }

    private func copyVersion(_ info: String) {
        let text = "Dayplify \(info)"
        #if os(macOS)
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        guard pasteboard.setString(text, forType: .string) else {
            copiedAt = nil
            error = String(localized: "Could not copy version info.")
            return
        }
        #else
        UIPasteboard.general.string = text
        #endif
        copiedAt = .now
    }
}

struct SettingsLabel: View {
    let title: String
    let symbol: String
    let color: Color

    var body: some View {
        #if os(macOS)
        HStack(spacing: SettingsRow.spacing) {
            SettingsIcon(symbol: symbol, color: color)
                .frame(width: SettingsRow.iconWidth)
            Text(title)
        }
        #else
        Label {
            Text(title)
        } icon: {
            SettingsIcon(symbol: symbol, color: color)
        }
        #endif
    }
}

private struct SettingsIcon: View {
    let symbol: String
    let color: Color
    #if os(macOS)
    @ScaledMetric(relativeTo: .body) private var size: CGFloat = 24
    #else
    @ScaledMetric(relativeTo: .body) private var size: CGFloat = 28
    #endif

    var body: some View {
        Image(systemName: symbol)
            .font(.system(size: size * 0.54, weight: .semibold))
            .foregroundStyle(.white)
            .frame(width: size, height: size)
            .background(color.gradient, in: RoundedRectangle(cornerRadius: size / 4, style: .continuous))
            .accessibilityHidden(true)
    }
}

private struct ReminderSettings: View {
    @EnvironmentObject private var store: Library
    @Environment(\.scenePhase) private var phase
    @State private var permission: UNAuthorizationStatus?
    @State private var requesting = false
    @State private var error: String?

    var body: some View {
        Section {
            let title = String(localized: "Local Reminders")
            #if os(iOS)
            Label {
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 12) {
                        Text(title).fixedSize()
                        Spacer(minLength: 0)
                        notificationControl.fixedSize()
                    }
                    VStack(alignment: .leading, spacing: 4) {
                        Text(title)
                        notificationControl.font(.subheadline)
                    }
                    .padding(.vertical, 4)
                }
            } icon: {
                SettingsIcon(symbol: "bell.fill", color: .pink)
            }
            #else
            LabeledContent { notificationControl } label: {
                SettingsLabel(title: title, symbol: "bell.fill", color: .pink)
            }
            #endif
        } footer: {
            if permission == .denied {
                Text(String(localized: "Allow notifications for Dayplify in system settings."))
            } else if let issue = store.reminderIssue {
                Text(issue)
            }
        }
        .task(id: phase) {
            if permission == nil || phase == .active { await refreshPermission() }
        }
        .problem($error)
    }

    @ViewBuilder private var notificationControl: some View {
        if requesting || permission == nil {
            ProgressView().controlSize(.small)
        } else if permission == .notDetermined {
            let allow = Button(String(localized: "Allow Notifications"), action: requestPermission)
            #if os(macOS)
            if #available(macOS 26, *) {
                allow.buttonBorderShape(.capsule)
            } else {
                allow
            }
            #else
            allow
            #endif
        } else {
            #if os(iOS)
            if let url = URL(string: UIApplication.openNotificationSettingsURLString) {
                Link(destination: url) {
                    HStack(spacing: 4) {
                        Text(status)
                        Image(systemName: "arrow.up.right").font(.caption)
                    }
                }
                .accessibilityHint(Text(String(localized: "Notification Settings")))
            }
            #else
            Text(status)
            #endif
        }
    }

    private var status: String {
        if permission == .denied { return String(localized: "Off") }
        if permission == .provisional { return String(localized: "Quiet Delivery") }
        return String(localized: "On")
    }

    private func refreshPermission() async {
        permission = await UNUserNotificationCenter.current().notificationSettings().authorizationStatus
    }

    private func requestPermission() {
        requesting = true
        Task {
            defer { requesting = false }
            do {
                _ = try await Reminders.shared.allow()
                await refreshPermission()
                await store.reload()
            } catch { self.error = error.localizedDescription }
        }
    }
}

private struct SyncButton: View {
    @EnvironmentObject private var store: Library

    var body: some View {
        Button {
            let visitID = store.core.visitID
            Task {
                guard visitID == store.core.visitID else { return }
                await store.syncIfNeeded(force: true)
            }
        } label: {
            SettingsLabel(title: String(localized: "Sync Now"), symbol: "arrow.triangle.2.circlepath", color: .blue)
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
        }
        #if os(macOS)
        .buttonStyle(.plain)
        #endif
        .disabled(!store.ready || store.syncing || store.changingAccounts)
    }
}

private struct AddAccountLink: View {
    @EnvironmentObject private var store: Library

    var body: some View {
        NavigationLink {
            AddAccountSettings(url: store.login?.url ?? "")
        } label: {
            SettingsLabel(title: String(localized: "Add Account"), symbol: "person.badge.plus", color: .blue)
        }
        .accessibilityIdentifier("settings-add-account")
    }
}

private struct AccountSettings: View {
    @EnvironmentObject private var store: Library
    @Environment(\.openURL) private var openURL
    @State private var error: String?
    @State private var confirm = false

    var body: some View {
        Form {
            Section {
                workspaceButton(nil)
                ForEach(store.accounts) { account in workspaceButton(account) }
                AddAccountLink()
            } header: { Text(String(localized: "Workspaces")) } footer: {
                Text(String(localized: "Each account has a separate library. Offline tasks stay on this device. Save edits in all windows before switching."))
            }
            Section {
                LabeledContent(String(localized: "Sync")) {
                    if store.syncing || store.changingAccounts { ProgressView().controlSize(.small) }
                    Text(store.status)
                }
                .accessibilityIdentifier("settings-sync-status")
                if let issue = store.accountIssue { Text(issue).foregroundStyle(.orange).font(.callout) }
                if let issue = store.syncIssue { Text(issue).foregroundStyle(.orange).font(.callout) }
                if let date = store.lastSync { LabeledContent(String(localized: "Last sync"), value: date.formatted()) }
                if store.connected { SyncButton() }
            }
            if let login = store.login {
                Section {
                    Button {
                        let failure = String(localized: "Could not open the security page. Check your server address and default browser.")
                        guard let page = login.securityURL else { error = failure; return }
                        openURL(page) { opened in
                            if !opened { error = failure }
                        }
                    } label: {
                        Label(String(localized: "Sign-in History and Security"), systemImage: "arrow.up.right.square")
                    }
                    .accessibilityIdentifier("settings-account-security")
                } footer: {
                    Text(String(localized: "Sign in again with your sync account in a browser to review sign-ins, manage sessions or change your password."))
                }
                Section {
                    Button(String(localized: "Sign Out"), role: .destructive) { confirm = true }
                        .confirmationDialog(String(localized: "Sign out of \(login.username)?"), isPresented: $confirm, titleVisibility: .visible) {
                            Button(String(localized: "Sign Out"), role: .destructive) {
                                let visitID = store.core.visitID
                                Task {
                                    guard visitID == store.core.visitID, store.login == login else { return }
                                    do { try await store.signOut() }
                                    catch { self.error = error.localizedDescription }
                                }
                            }
                        } message: {
                            Text(String(localized: "Local files and unsynced changes stay on this device. Sign in again to access them."))
                        }
                }
            }
        }
        .formStyle(.grouped)
        .navigationTitle(String(localized: "Accounts & Sync"))
        #if os(iOS)
        .navigationBarTitleDisplayMode(.inline)
        #endif
        .disabled(store.changingAccounts || store.importing)
        .problem($error)
    }

    private func workspaceButton(_ account: Login?) -> some View {
        let name = account?.profile ?? Workspaces.offline
        let active = name == store.workspace
        return Button {
            let visitID = store.core.visitID
            Task {
                guard visitID == store.core.visitID else { return }
                do { try await store.select(name) }
                catch { self.error = error.localizedDescription }
            }
        } label: {
            HStack(spacing: SettingsRow.spacing) {
                Image(systemName: account == nil ? "internaldrive" : "person.crop.circle")
                    .font(.title3)
                    .frame(minWidth: SettingsRow.iconWidth)
                    .foregroundStyle(.secondary)
                VStack(alignment: .leading) {
                    Text(account?.username ?? String(localized: "Offline workspace"))
                    if let account {
                        Text(account.url).font(.caption).foregroundStyle(.secondary)
                            #if os(macOS)
                            .lineLimit(1).truncationMode(.middle).help(account.url)
                            #endif
                    }
                }
                Spacer()
                if active { Image(systemName: "checkmark").foregroundStyle(Color.accentColor) }
            }
            .frame(minHeight: 24)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(store.testing)
        .accessibilityAddTraits(active ? .isSelected : [])
    }
}

private struct AddAccountSettings: View {
    @EnvironmentObject private var store: Library
    @Environment(\.dismiss) private var dismiss
    @State var url: String
    @State private var username = ""
    @State private var password = ""
    @State private var registering = false
    @State private var error: String?
    #if os(iOS)
    private enum Field { case server, username, password }
    @FocusState private var focused: Field?
    #endif

    var body: some View {
        accountForm
            .navigationTitle(String(localized: "Add Account"))
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .disabled(store.changingAccounts || store.importing)
            .onDisappear { password = "" }
            .problem($error)
    }

    private var modePicker: some View {
        Picker(String(localized: "Account"), selection: $registering) {
            Text(String(localized: "Sign In")).tag(false)
            Text(String(localized: "Register")).tag(true)
        }
        .pickerStyle(.segmented)
        .onChange(of: registering) { _ in password = "" }
    }

    @ViewBuilder private var accountForm: some View {
        #if os(macOS)
        ScrollView {
            VStack(spacing: 20) {
                modePicker.labelsHidden().controlSize(.large)
                Form { credentials }
                    .formStyle(.columns)
                    .textFieldStyle(.roundedBorder)
                    .controlSize(.large)
                guidance
                    .font(.callout)
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
                submit
                    .buttonStyle(.borderedProminent)
                    .controlSize(.large)
                    .keyboardShortcut(.defaultAction)
                    .frame(maxWidth: .infinity, alignment: .trailing)
                Divider()
                workspaceNote
                    .font(.callout)
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(maxWidth: 460)
            .padding(28)
            .frame(maxWidth: .infinity)
        }
        #else
        Form {
            modePicker
                .labelsHidden()
                .listRowInsets(EdgeInsets())
                .listRowBackground(Color.clear)
            Section { credentials } footer: { guidance }
            Section {
                submit
                    .buttonStyle(.borderedProminent)
                    .controlSize(.large)
                    .listRowInsets(EdgeInsets())
                    .listRowBackground(Color.clear)
            } footer: { workspaceNote }
        }
        .formStyle(.grouped)
        .scrollDismissesKeyboard(.interactively)
        #endif
    }

    @ViewBuilder private var credentials: some View {
        TextField(String(localized: "Server address"), text: $url)
            .autocorrectionDisabled()
            .accessibilityIdentifier("settings-server")
            #if os(iOS)
            .textInputAutocapitalization(.never).keyboardType(.URL)
            .focused($focused, equals: .server)
            .submitLabel(.next)
            .onSubmit { focused = .username }
            #endif
        TextField(String(localized: "Username"), text: $username)
            .autocorrectionDisabled()
            .accessibilityIdentifier("settings-username")
            #if os(iOS)
            .textInputAutocapitalization(.never).keyboardType(.asciiCapable).textContentType(.username)
            .focused($focused, equals: .username)
            .submitLabel(.next)
            .onSubmit { focused = .password }
            #endif
        SecureField(String(localized: "Password"), text: $password)
            #if os(iOS)
            .textContentType(registering ? .newPassword : .password)
            .focused($focused, equals: .password)
            .submitLabel(.go)
            #endif
            .onSubmit(authenticate)
    }

    @ViewBuilder private var guidance: some View {
        if registering {
            Text(String(localized: "Use 3–32 letters (A–Z), digits, periods, underscores or hyphens. Usernames are case-insensitive. Passwords must have 8–128 characters."))
        } else {
            Text(String(localized: "Use your server’s HTTPS address. This device saves the session in Keychain."))
        }
    }

    private var workspaceNote: some View {
        Text(String(localized: "Each account has a separate library. Offline tasks stay on this device. Save edits in all windows before switching."))
    }

    private var submit: some View {
        Button(action: authenticate) {
            Group {
                if store.changingAccounts {
                    ProgressView().controlSize(.small)
                } else {
                    Text(registering ? String(localized: "Register") : String(localized: "Sign In"))
                }
            }
            #if os(iOS)
            .frame(maxWidth: .infinity)
            #endif
        }
        .disabled(store.testing || url.trimmed.isEmpty || username.trimmed.isEmpty || password.isEmpty)
    }

    private func authenticate() {
        guard !store.testing, !store.changingAccounts, !url.trimmed.isEmpty, !username.trimmed.isEmpty, !password.isEmpty else { return }
        let secret = password
        let visitID = store.core.visitID
        password = ""
        Task { [url, username, registering] in
            guard visitID == store.core.visitID else { return }
            do {
                try await store.authenticate(url: url, username: username, password: secret, register: registering)
                // A workspace change resets the entire settings stack in every window.
                if visitID == store.core.visitID { dismiss() }
            } catch { self.error = error.localizedDescription }
        }
    }
}

private struct ImportSettings: View {
    @Environment(\.colorScheme) private var scheme
    @EnvironmentObject private var store: Library
    @ObservedObject var flow: TodoImport
    @State private var selecting = false

    var body: some View {
        // Keep the window anchor and cancellation handler mounted when the
        // sign-in result replaces the form, including when retrying.
        ZStack {
            if let result = flow.signInResult {
                GeometryReader { size in
                    ScrollView {
                        MicrosoftSignInPage(result: result,
                            busy: !flow.active && (store.importing || store.changingAccounts || !store.ready),
                            proceed: { flow.continueAfterSignIn(store) }, close: flow.cancel)
                            .frame(minHeight: size.size.height)
                    }
                }
                .background(MicrosoftSignInPage.background(for: scheme))
            } else {
                importForm
            }
        }
        .background(ImportWindow(flow: flow))
        .navigationTitle(String(localized: "Import from To Do"))
        #if os(iOS)
        .navigationBarTitleDisplayMode(.inline)
        .navigationBarBackButtonHidden(flow.active)
        .toolbar(flow.signInResult == nil ? .automatic : .hidden, for: .navigationBar)
        .toolbar {
            if flow.canCancel && flow.signInResult == nil {
                ToolbarItem(placement: .cancellationAction) { cancelButton }
            }
        }
        #else
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.willCloseNotification)) { notification in
            if let window = notification.object as? NSWindow, window === flow.view?.window { flow.cancel() }
        }
        #endif
        .onDisappear {
            // A full-screen document picker can temporarily hide this view on iPhone.
            if flow.exportDocument == nil { flow.cancel() }
        }
        .fileImporter(isPresented: $selecting, allowedContentTypes: [.json]) { result in
            do { flow.previewFile(try result.get(), in: store) }
            catch { flow.error = error.localizedDescription }
        }
        .fileExporter(isPresented: Binding(
            get: { flow.exportDocument != nil },
            set: { if !$0 { flow.exportDocument = nil } }
        ), document: flow.exportDocument, contentType: .json, defaultFilename: "Microsoft To Do.json") { result in
            flow.exportFinished(result)
        }
        .problem($flow.error)
    }

    private var importForm: some View {
        Form {
            Section {
                LabeledContent(String(localized: "Import into"), value: store.login?.username ?? String(localized: "Offline workspace"))
                if let login = store.login {
                    LabeledContent(String(localized: "Server address"), value: login.url)
                }
            } footer: {
                if store.connected { Text(String(localized: "Source metadata will sync with your tasks. Update the server and all clients before importing.")) }
            }
            switch flow.phase {
            case .idle:
                if store.importing {
                    Text(String(localized: "An import is open in another window."))
                } else {
                    importSources.disabled(!store.ready || store.changingAccounts)
                }
            case .signingIn:
                ProgressView(String(localized: "Waiting for Microsoft sign-in…"))
            case .loadingLists:
                ProgressView(String(localized: "Reading Microsoft To Do lists…"))
            case .authorization:
                EmptyView()
            case .choosingLists:
                listPicker
            case .reading:
                ProgressView(String(localized: "Preparing import preview…"))
            case .preview(let preview):
                Section(String(localized: "Import Preview")) {
                    if let file = flow.file {
                        Label(file.lastPathComponent, systemImage: "doc.text")
                    } else {
                        Label("Microsoft To Do", systemImage: "checklist")
                        if !flow.selection.attachments { attachmentWarning }
                    }
                    importSummary(preview.summary)
                }
                if flow.file == nil { saveCopy }
                Section {
                    Button(String(localized: "Confirm Import")) { flow.confirm() }
                        .disabled(!store.ready || !preview.summary.hasChanges)
                        .accessibilityIdentifier("settings-confirm-import")
                    if flow.file == nil {
                        Button(String(localized: "Change List Selection")) { flow.reselect() }
                    }
                }
                .disabled(flow.exporting)
            case .confirming:
                ProgressView(String(localized: "Importing…"))
            }
            #if os(macOS)
            if flow.canCancel { cancelButton }
            #endif
            if let status = flow.status {
                Label { Text(status) } icon: {
                    Image(systemName: "checkmark.circle.fill").foregroundStyle(.green)
                }
            }
        }
        .formStyle(.grouped)
    }

    private var cancelButton: some View {
        Button(String(localized: "Cancel"), role: .cancel) { flow.cancel() }
            .accessibilityIdentifier("settings-cancel-import")
    }

    private var saveCopy: some View {
        Section {
            if flow.preparingExport {
                ProgressView(String(localized: "Preparing JSON file…"))
            } else {
                Button(action: flow.prepareExport) {
                    Label(String(localized: "Save as JSON…"), systemImage: "square.and.arrow.up")
                }
                .accessibilityIdentifier("settings-microsoft-export")
            }
            if let name = flow.savedFilename {
                Label(String(localized: "Saved “\(name)”."), systemImage: "checkmark.circle")
            }
        } footer: {
            Text(String(localized: "This unencrypted file includes every task in the selected lists, even previously imported tasks, and any attachments downloaded this time. Saving the file won’t start the import."))
        }
    }

    @ViewBuilder private var importSources: some View {
        Section {
            Button { flow.signIn(store) } label: {
                #if os(macOS)
                SettingsLabel(title: String(localized: "Sign in with Microsoft"), symbol: "person.crop.circle", color: .blue)
                    .frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
                #else
                Label(String(localized: "Sign in with Microsoft"), systemImage: "person.crop.circle")
                #endif
            }
            #if os(macOS)
            .buttonStyle(.plain)
            #endif
            .accessibilityIdentifier("settings-microsoft-sign-in")
        } footer: {
            Text(String(localized: "Read Microsoft To Do once and choose lists to import. Dayplify won’t change the originals or save your Microsoft sign-in."))
        }
        Section {
            Button { selecting = true } label: {
                #if os(macOS)
                SettingsLabel(title: String(localized: "Choose File…"), symbol: "folder", color: .indigo)
                    .frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
                #else
                Label(String(localized: "Choose File…"), systemImage: "folder")
                #endif
            }
            #if os(macOS)
            .buttonStyle(.plain)
            #endif
            .accessibilityIdentifier("settings-choose-file")
        } footer: {
            Text(String(localized: "Choose a prepared Graph JSON file. Preview it before importing. Existing items keep your edits."))
        }
    }

    @ViewBuilder private var listPicker: some View {
        Section(String(localized: "Microsoft To Do Lists")) {
            Toggle(String(localized: "Select All (\(flow.selection.selected.count.formatted()) of \(flow.selection.lists.count.formatted()))"),
                   isOn: $flow.selection.allSelected)
                .accessibilityIdentifier("settings-microsoft-all")
            ForEach(flow.selection.lists) { list in
                Toggle(isOn: Binding(get: { flow.selection.selected.contains(list.id) }, set: { selected in
                    if selected { flow.selection.selected.insert(list.id) } else { flow.selection.selected.remove(list.id) }
                })) {
                    VStack(alignment: .leading) {
                        Text(verbatim: list.name)
                        if list.shared {
                            Label(String(localized: "Shared"), systemImage: "person.2")
                                .font(.caption).foregroundStyle(.secondary)
                        }
                    }
                }
            }
        }
        Section {
            Toggle(String(localized: "Include Attachments"), isOn: $flow.selection.attachments)
                .accessibilityIdentifier("settings-microsoft-attachments")
        } footer: {
            if !flow.selection.attachments { attachmentWarning }
        }
        Section {
            Button(String(localized: "Preview Import")) { flow.previewLists() }
                .disabled(flow.selection.selected.isEmpty || !store.ready)
                .accessibilityIdentifier("settings-microsoft-preview")
        } footer: {
            Text(String(localized: "Importing again can add missing source metadata without changing your edits."))
        }
    }

    private var attachmentWarning: some View {
        Text(String(localized: "Importing these tasks again won’t add skipped attachments."))
            .foregroundStyle(.orange)
    }

    @ViewBuilder private func importSummary(_ summary: ImportReport.Summary) -> some View {
        LabeledContent(String(localized: "New lists"), value: summary.lists.formatted())
        LabeledContent(String(localized: "New tasks"), value: summary.tasks.formatted())
        LabeledContent(String(localized: "Completed"), value: summary.completed.formatted())
        LabeledContent(String(localized: "Steps"), value: summary.steps.formatted())
        LabeledContent(String(localized: "Attachments"), value: summary.attachments.formatted())
        LabeledContent(String(localized: "Previously imported"), value: summary.skipped.formatted())
        if let count = summary.backfilled, count > 0 {
            LabeledContent(String(localized: "Source records added"), value: count.formatted())
        }
        ForEach(summary.warnings.keys.sorted(), id: \.self) { reason in
            Text("\(reason) × \(summary.warnings[reason] ?? 0)").foregroundStyle(.orange)
        }
    }
}
