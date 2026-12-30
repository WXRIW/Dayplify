import SwiftUI
import UIKit
import UniformTypeIdentifiers
import WidgetKit

final class ShareViewController: UIViewController {
    override func viewDidLoad() {
        super.viewDidLoad()
        guard let context = extensionContext else { return }
        let host = UIHostingController(rootView: ShareForm(context: context))
        addChild(host)
        host.view.frame = view.bounds
        host.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(host.view)
        host.didMove(toParent: self)
    }
}

private struct ShareForm: View {
    let context: NSExtensionContext
    @State private var title = ""
    @State private var notes = ""
    @State private var list = "inbox"
    @State private var today = false
    @State private var lists: [Item] = []
    @State private var ready = false
    @State private var saving = false
    @State private var message: String?
    @State private var core: Core?

    var body: some View {
        NavigationStack {
            Form {
                if !ready { ProgressView(String(localized: "Loading shared content…")) }
                if let message { Text(message).foregroundStyle(.red) }
                Section {
                    TextField(String(localized: "Task name"), text: $title, axis: .vertical)
                    TextField(String(localized: "Note or link"), text: $notes, axis: .vertical).lineLimit(2...8)
                }
                Section {
                    Picker(String(localized: "List"), selection: $list) {
                        Text(String(localized: "Tasks")).tag("inbox")
                        ForEach(lists) { item in Text(item.title).tag(item.id) }
                    }
                    Toggle(String(localized: "Include in My Day"), isOn: $today)
                }
            }
            .disabled(!ready || saving)
            .navigationTitle(String(localized: "Add to Dayplify"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(String(localized: "Cancel")) { context.cancelRequest(withError: CocoaError(.userCancelled)) }
                        .disabled(saving)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(String(localized: "Add"), action: save).disabled(!ready || saving || title.trimmed.isEmpty)
                }
            }
        }
        .task { await load() }
    }

    private func load() async {
        do {
            let target = try Workspaces.shared.activeCore()
            lists = try await target.snapshot().activeLists
            core = target
            let inputs = context.inputItems.compactMap { $0 as? NSExtensionItem }
            let providers = inputs.flatMap { $0.attachments ?? [] }
            let supplied = inputs.compactMap { $0.attributedContentText?.string.trimmed }.first { !$0.isEmpty } ?? ""
            let urlType = UTType.url.identifier
            let textType = UTType.plainText.identifier
            let draft: SharedTaskDraft
            if let provider = providers.first(where: { $0.hasItemConformingToTypeIdentifier(urlType) }),
               let link = try await provider.loadItem(forTypeIdentifier: urlType) as? URL {
                draft = SharedTaskDraft(text: supplied, link: link, suggestedName: provider.suggestedName)
            } else {
                var text = supplied
                if let provider = providers.first(where: { $0.hasItemConformingToTypeIdentifier(textType) }),
                   let shared = try await provider.loadItem(forTypeIdentifier: textType) as? String {
                    text = shared.trimmed
                }
                draft = SharedTaskDraft(text: text)
            }
            title = draft.title
            notes = draft.notes
            ready = true
        } catch { message = error.localizedDescription }
    }

    private func save() {
        guard !saving, !title.trimmed.isEmpty, let core else { return }
        saving = true
        Task {
            do {
                guard try Workspaces.shared.isCurrent(core) else {
                    throw DayplifyError(String(localized: "The workspace changed. Reopen the share sheet and try again."))
                }
                try await core.capture(title: title, list: list, notes: notes, today: today)
                WidgetCenter.shared.reloadAllTimelines()
                context.completeRequest(returningItems: nil)
            } catch {
                message = error.localizedDescription
                saving = false
            }
        }
    }
}
