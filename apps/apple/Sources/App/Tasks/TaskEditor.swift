import SwiftUI
import UniformTypeIdentifiers

struct FileCopy: FileDocument {
    static let readableContentTypes: [UTType] = [.data]
    let data: Data
    init(data: Data) { self.data = data }
    init(configuration: ReadConfiguration) throws { data = configuration.file.regularFileContents ?? Data() }
    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper { FileWrapper(regularFileWithContents: data) }
}

struct TaskEditor: View {
    @EnvironmentObject private var store: Library
    @Binding var draft: TaskDraft
    let visitID: UUID?
    let inInspector: Bool
    let cancel: () -> Void
    let saved: () -> Void
    @State private var addingStep = false
    @State private var choosingFile = false
    @State private var exporting = false
    @State private var transfer: FileCopy?
    @State private var filename = ""
    @State private var saving = false
    @State private var busy = false
    @State private var delete = false
    @State private var error: String?

    private var current: Item? { store.data.activeTasks.first { $0.id == draft.id && $0.visitID == visitID } }
    private var changed: Bool { draft.isDirty }

    var body: some View {
        NavigationStack {
            Form {
                if let item = current {
                    titleSection(item)
                    schedule(item)
                    #if os(iOS)
                    Section(String(localized: "Steps")) { steps(item) }
                    #endif
                    Section(String(localized: "Notes")) {
                        TextField(String(localized: "Add a note"), text: $draft.notes,
                                  prompt: Text(String(localized: "Add a note")), axis: .vertical)
                            #if os(macOS)
                            .labelsHidden()
                            .textFieldStyle(.plain)
                            .multilineTextAlignment(.leading)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            #endif
                            .lineLimit(3...14).accessibilityIdentifier("notes")
                    }
                    files(item)
                    history(item)
                    Section {
                        Button(role: .destructive) { delete = true } label: {
                            Label(String(localized: "Delete Task"), systemImage: "trash")
                                #if os(macOS)
                                .labelStyle(EditorRowLabel())
                                #endif
                                .foregroundStyle(.red)
                        }
                        #if os(macOS)
                        .buttonStyle(.borderless)
                        #else
                        .tint(.red)
                        #endif
                        .confirmationDialog(String(localized: "Delete this task and discard unsaved changes?"), isPresented: $delete, titleVisibility: .visible) {
                            Button(String(localized: "Delete Task"), role: .destructive) {
                                saving = true
                                Task {
                                    defer { saving = false }
                                    do { try await edit(item, ["deleted": .flag(true)]); saved() }
                                    catch { self.error = error.localizedDescription }
                                }
                            }
                        } message: {
                            if changed {
                                Text(String(localized: "You can restore this task from Recently Deleted for 30 days. Unsaved edits will be lost."))
                            } else {
                                Text(String(localized: "You can restore this task from Recently Deleted for 30 days."))
                            }
                        }
                    } footer: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(String(localized: "Created \(Date(timeIntervalSince1970: Double(item.created) / 1000).formatted())"))
                            if let completed = item.completed_at {
                                Text(String(localized: "Completed \(Date(timeIntervalSince1970: Double(completed) / 1000).formatted())"))
                            }
                        }
                    }
                } else {
                    Section(String(localized: "Task removed")) {
                        Text(String(localized: "Copy your unsaved changes or restore the task from Recently Deleted."))
                        Text(draft.title).textSelection(.enabled)
                        Text(draft.notes).textSelection(.enabled)
                        if draft.renamingStep != nil { Text(draft.stepTitle).textSelection(.enabled) }
                        if !draft.newStep.isEmpty { Text(draft.newStep).textSelection(.enabled) }
                    }
                }
            }
            .formStyle(.grouped)
            .disabled(saving)
            .navigationTitle(String(localized: "Task Details"))
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { closeButton }
                #if os(macOS)
                if inInspector {
                    if #available(macOS 26, *) {
                        ToolbarItem(placement: .principal) { inspectorTitle }
                            .sharedBackgroundVisibility(.hidden)
                    } else {
                        ToolbarItem(placement: .principal) { inspectorTitle }
                    }
                }
                #endif
                // Steps, attachments and toggles can commit immediately.
                // Only offer Save while an edit is still pending.
                if changed {
                    ToolbarItem(placement: savePlacement) { saveButton }
                }
            }
        }
        .onChange(of: current) { value in
            guard let value else { return }
            if !changed, draft.renamingStep == nil { draft = TaskDraft(value) }
            else { draft.refreshSchedule(from: value) }
        }
        .problem($error)
    }

    #if os(macOS)
    private var inspectorTitle: some View {
        Text(String(localized: "Task Details")).font(.headline).lineLimit(1)
    }

    @ViewBuilder private func sheetButton(_ title: String, action: @escaping () -> Void) -> some View {
        let button = Button(title, action: action)
        if #available(macOS 26, *) {
            button.controlSize(.large).buttonBorderShape(.capsule)
        } else {
            button
        }
    }
    #endif

    private var savePlacement: ToolbarItemPlacement {
        #if os(macOS)
        if inInspector { return .primaryAction }
        #endif
        return .confirmationAction
    }

    private var closeButton: some View {
        let title = changed ? String(localized: "Cancel") : String(localized: "Close")
        return Group {
            #if os(iOS)
            if #available(iOS 26, *) {
                Button(role: changed ? .cancel : .close, action: cancel)
            } else {
                Button(title, action: cancel)
            }
            #else
            if inInspector {
                Button(action: cancel) { Label(title, systemImage: "xmark") }
                    .labelStyle(.iconOnly)
            } else {
                sheetButton(title, action: cancel)
            }
            #endif
        }
        .help(title)
        .disabled(saving)
        .accessibilityIdentifier("cancel-task")
    }

    private var saveButton: some View {
        let title = String(localized: "Save")
        return Group {
            #if os(iOS)
            if #available(iOS 26, *) {
                Button(role: .confirm, action: save)
                    .accessibilityLabel(title)
            } else {
                Button(title, action: save)
            }
            #else
            if inInspector {
                Button(action: save) { Label(title, systemImage: "checkmark") }
                    .labelStyle(.iconOnly)
                    .buttonStyle(.borderedProminent)
                    .help(title)
            } else {
                sheetButton(title, action: save)
            }
            #endif
        }
        .keyboardShortcut("s", modifiers: .command)
        .accessibilityIdentifier("save-task")
        .disabled(saving || busy || addingStep || !draft.canSave(in: current))
    }

    private func titleSection(_ item: Item) -> some View {
        let done = Binding(get: { item.done }, set: { set(item, ["done": .flag($0)]) })
        let star = Binding(get: { item.star }, set: { set(item, ["star": .flag($0)]) })
        return Section {
            #if os(macOS)
            // Reuse the task list's control columns so steps line up under the title.
            HStack(spacing: TaskColumns.spacing) {
                completionToggle(item.done ? String(localized: "Mark as incomplete") : String(localized: "Mark as completed"),
                                 isOn: done)
                    .accessibilityIdentifier("editor-toggle")
                TextField(String(localized: "Task name"), text: $draft.title,
                          prompt: Text(String(localized: "Task name")), axis: .vertical)
                    .labelsHidden()
                    .textFieldStyle(.plain)
                    .multilineTextAlignment(.leading)
                    .font(.title3.weight(.semibold))
                    .lineLimit(1...5)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .accessibilityIdentifier("edit-title")
                let action = item.star ? String(localized: "Remove importance") : String(localized: "Mark as important")
                Toggle(isOn: star) {
                    Label(action, systemImage: item.star ? "star.fill" : "star")
                        .font(.system(size: 15))
                        .labelStyle(EditorIconLabel())
                }
                .toggleStyle(.button)
                .buttonStyle(.borderless)
                .tint(item.star ? Color.orange : .secondary)
                .help(action)
                .accessibilityIdentifier("editor-star")
            }
            .padding(.vertical, 4)
            steps(item)
            #else
            TextField(String(localized: "Task name"), text: $draft.title, axis: .vertical)
                .font(.headline).accessibilityIdentifier("edit-title")
            Toggle(isOn: done) {
                Label(String(localized: "Completed"), systemImage: item.done ? "checkmark.circle.fill" : "circle")
            }
            Toggle(isOn: star) {
                Label(String(localized: "Important"), systemImage: item.star ? "star.fill" : "star")
            }
            Toggle(isOn: dayBinding(item)) {
                Label(String(localized: "My Day"), systemImage: "sun.max")
            }
            listPicker
            #endif
        }
    }

    private func dayBinding(_ item: Item) -> Binding<Bool> {
        Binding(get: { draft.inDay(store.today, current: item) },
                set: { set(item, Item.dayChange(store.today, included: $0)) })
    }

    private var listPicker: some View {
        Picker(selection: $draft.list) {
            Text(String(localized: "Tasks")).tag("inbox")
            if draft.list != "inbox", !store.data.activeLists.contains(where: { $0.id == draft.list }) {
                Text(String(localized: "List unavailable")).tag(draft.list).disabled(true)
            }
            ForEach(store.data.activeLists) { list in Text(list.title).tag(list.id) }
        } label: {
            Label(String(localized: "Containing list"), systemImage: "list.bullet")
                #if os(macOS)
                .labelStyle(EditorRowLabel())
                #endif
        }
    }

    private func schedule(_ item: Item) -> some View {
        Section {
            #if os(macOS)
            scheduleRow(String(localized: "My Day"), symbol: "sun.max", enabled: dayBinding(item)) { EmptyView() }
            #endif
            scheduleRow(String(localized: "Due date"), symbol: "calendar",
                        enabled: Binding(get: { draft.due != nil }, set: { draft.due = $0 ? store.today : nil })) {
                if let due = draft.due {
                    let calendar = Dates.dueCalendar()
                    if let date = Dates.date(due, in: calendar) {
                        DatePicker(String(localized: "Date"), selection: Binding(get: { date },
                            set: { draft.due = Dates.day($0, in: calendar) }), displayedComponents: .date)
                            .environment(\.timeZone, calendar.timeZone)
                    } else {
                        Text(verbatim: due)
                    }
                }
            }
            scheduleRow(String(localized: "Remind me"), symbol: "bell",
                        enabled: Binding(get: { draft.reminder != nil }, set: { enabled in
                draft.reminder = enabled ? Calendar.current.date(byAdding: .hour, value: 1, to: .now) : nil
            })) {
                if let reminder = draft.reminder {
                    let time = Binding(get: { draft.reminder ?? reminder },
                        set: { if draft.reminder != nil { draft.reminder = $0 } })
                    let picker = DatePicker(String(localized: "Reminder time"), selection: time,
                                            displayedComponents: [.date, .hourAndMinute])
                    #if os(iOS)
                    ViewThatFits(in: .horizontal) {
                        picker.fixedSize()
                        VStack(alignment: .trailing) {
                            DatePicker(String(localized: "Date"), selection: time, displayedComponents: .date)
                            DatePicker(String(localized: "Reminder time"), selection: time, displayedComponents: .hourAndMinute)
                        }
                    }
                    .labelsHidden()
                    .frame(maxWidth: .infinity, alignment: .trailing)
                    #else
                    picker
                    #endif
                }
            }
            if let reminder = draft.reminder {
                if reminder <= .now {
                    Text(String(localized: "This time has passed. Choose a time in the future.")).font(.caption).foregroundStyle(.orange)
                }
                if let issue = store.reminderIssue {
                    Text(issue).font(.caption).foregroundStyle(.secondary)
                }
            }
            #if os(macOS)
            listPicker.lineLimit(1).truncationMode(.tail)
            #endif
        }
    }

    @ViewBuilder private func scheduleRow<DateControl: View>(_ title: String, symbol: String, enabled: Binding<Bool>,
                                                           @ViewBuilder date: () -> DateControl) -> some View {
        #if os(macOS)
        HStack(spacing: TaskColumns.spacing) {
            // Make room for wide regional date/time formats without shrinking the picker.
            let icon = Image(systemName: symbol)
                .frame(width: TaskColumns.control)
                .foregroundStyle(enabled.wrappedValue ? Color.accentColor : .secondary)
            ViewThatFits(in: .horizontal) {
                HStack(spacing: TaskColumns.spacing) { icon; Text(title) }
                icon
            }
            .accessibilityHidden(true)
            Spacer(minLength: 0)
            date().labelsHidden().controlSize(.small).fixedSize()
            Toggle(title, isOn: enabled).toggleStyle(.switch).labelsHidden().fixedSize()
        }
        .help(title)
        #else
        Toggle(isOn: enabled) { Label(title, systemImage: symbol) }
        date()
        #endif
    }

    private func steps(_ item: Item) -> some View {
        Group {
            let steps = item.steps
            if draft.renamedStepMissing(in: item) {
                VStack(alignment: .leading, spacing: 8) {
                    Text(String(localized: "This step was deleted. Copy the new title before canceling the rename."))
                        .font(.callout).foregroundStyle(.secondary)
                    Text(draft.stepTitle).textSelection(.enabled)
                    Button(String(localized: "Cancel Rename")) { draft.cancelRename() }
                        .buttonStyle(.borderless)
                }
            }
            ForEach(steps, id: \.key) { key, value in
                VStack(alignment: .trailing, spacing: 8) {
                    HStack(spacing: TaskColumns.stepSpacing) {
                        let action = value.done ? String(localized: "Mark step as incomplete") : String(localized: "Complete step")
                        completionToggle(action, isOn: Binding(get: { value.done }, set: { done in
                            var change = value
                            change.done = done
                            set(item, [key: .step(change)])
                        }))
                        .disabled(draft.renamingStep == key)
                        .accessibilityLabel(Text(verbatim: action + " " + value.title))
                        .accessibilityIdentifier("step-toggle-" + value.title)
                        if draft.renamingStep == key {
                            TextField(String(localized: "Step title"), text: $draft.stepTitle)
                                #if os(macOS)
                                .labelsHidden()
                                .textFieldStyle(.plain)
                                .multilineTextAlignment(.leading)
                                #endif
                                .onSubmit { rename(key) }
                                .submitLabel(.done)
                        } else {
                            Button { draft.beginRenaming(key, in: item) } label: {
                                Text(value.title).strikethrough(value.done).foregroundStyle(.primary)
                                    .multilineTextAlignment(.leading)
                                    #if os(macOS)
                                    .fixedSize(horizontal: false, vertical: true)
                                    #endif
                                    .frame(maxWidth: .infinity, alignment: .leading)
                            }
                            .buttonStyle(.plain)
                            .disabled(draft.renamingStep != nil)
                            #if os(macOS)
                            removeButton(item, key: key, title: String(localized: "Remove Step"))
                                .labelStyle(EditorIconLabel())
                            #endif
                        }
                    }
                    if draft.renamingStep == key {
                        HStack(spacing: 16) {
                            Button(String(localized: "Cancel"), role: .cancel) { draft.cancelRename() }
                            Button(String(localized: "Save")) { rename(key) }.disabled(draft.stepTitle.trimmed.isEmpty)
                        }
                    }
                }
                .buttonStyle(.borderless)
                #if os(iOS)
                .listRowInsets(TaskColumns.stepInsets)
                #endif
                .contextMenu {
                    if draft.renamingStep == nil {
                        Button(String(localized: "Rename")) { draft.beginRenaming(key, in: item) }
                        removeButton(item, key: key, title: String(localized: "Remove Step"))
                    }
                }
                .deleteDisabled(draft.renamingStep == key)
            }
            #if os(iOS)
            .onDelete { indices in
                set(item, Dictionary(uniqueKeysWithValues: indices.map { (steps[$0].key, .null) }))
            }
            #endif
            HStack(spacing: TaskColumns.stepSpacing) {
                Button { addStep(item) } label: {
                    Label(String(localized: "Save Step"), systemImage: "plus.circle")
                        #if os(iOS)
                        .labelStyle(.iconOnly)
                        .font(.title3)
                        .frame(minWidth: TaskColumns.control, minHeight: 44)
                        #else
                        .font(.system(size: 15))
                        .labelStyle(EditorIconLabel())
                        #endif
                }
                .buttonStyle(.borderless).disabled(addingStep || draft.newStep.trimmed.isEmpty)
                .accessibilityIdentifier("add-step")
                let prompt = steps.isEmpty ? String(localized: "Add step") : String(localized: "Next step")
                TextField(String(localized: "Add step"), text: $draft.newStep, prompt: Text(prompt))
                    .onSubmit { addStep(item) }
                    #if os(macOS)
                    .labelsHidden()
                    .textFieldStyle(.plain)
                    .multilineTextAlignment(.leading)
                    #endif
                    .accessibilityIdentifier("new-step")
            }
            #if os(iOS)
            .listRowInsets(TaskColumns.stepInsets)
            #endif
        }
    }

    private func removeButton(_ item: Item, key: String, title: String) -> some View {
        Button(role: .destructive) { set(item, [key: .null]) } label: {
            Label(title, systemImage: "trash")
        }
        .help(title)
    }

    private func rename(_ key: String) {
        guard !saving, !draft.stepTitle.trimmed.isEmpty else { return }
        guard let change = draft.changes[key] else { draft.cancelRename(); return }
        let original = draft.original
        saving = true
        Task {
            defer { saving = false }
            do {
                try await edit(original, [key: change])
                draft.cancelRename()
                if let current, !changed { draft = TaskDraft(current) }
            } catch {
                self.error = error.localizedDescription
                await store.reload()
            }
        }
    }

    private func addStep(_ item: Item) {
        let value = draft.newStep
        guard !value.trimmed.isEmpty, !addingStep else { return }
        let revision = draft.newStepRevision
        addingStep = true
        Task {
            defer { addingStep = false }
            do {
                try await edit(item, ["step:" + UUID().uuidString: .step(Step(title: value.trimmed))])
                draft.finishAddingStep(revision)
                if let current, !changed { draft = TaskDraft(current) }
            } catch { self.error = error.localizedDescription }
        }
    }

    private func files(_ item: Item) -> some View {
        let core = store.core
        return Section {
            let files = item.files
            ForEach(files, id: \.key) { key, file in
                HStack(spacing: TaskColumns.spacing) {
                    Button { export(file) } label: {
                        let local = !store.connected || store.data.cached.contains(file.hash)
                        let symbol = local ? "square.and.arrow.up" : "icloud.and.arrow.down"
                        HStack(spacing: TaskColumns.spacing) {
                            Image(systemName: symbol)
                                #if os(macOS)
                                .frame(width: TaskColumns.control)
                                #endif
                            VStack(alignment: .leading, spacing: 2) {
                                Text(file.name).foregroundStyle(.primary)
                                    .lineLimit(2).truncationMode(.middle)
                                    .multilineTextAlignment(.leading)
                                Text(file.size, format: .byteCount(style: .file))
                                    .font(.caption).foregroundStyle(.secondary)
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                        }
                        .contentShape(Rectangle())
                        .help(file.name)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    #if os(macOS)
                    removeButton(item, key: key, title: String(localized: "Remove Attachment"))
                        .labelStyle(EditorIconLabel())
                    #endif
                }
                .buttonStyle(.borderless)
                .contextMenu { removeButton(item, key: key, title: String(localized: "Remove Attachment")) }
            }
            #if os(iOS)
            .onDelete { indices in
                set(item, Dictionary(uniqueKeysWithValues: indices.map { (files[$0].key, .null) }))
            }
            #endif
            Button { choosingFile = true } label: {
                Label(String(localized: "Add Attachment"), systemImage: "paperclip")
                    #if os(macOS)
                    .labelStyle(EditorRowLabel())
                    #endif
                if busy { ProgressView().controlSize(.small) }
            }
            #if os(macOS)
            .buttonStyle(.borderless)
            #endif
        } footer: {
            Text(String(localized: "Up to 25 MiB per file. Steps and attachments are saved immediately."))
        }
        .disabled(busy)
        .fileImporter(isPresented: $choosingFile, allowedContentTypes: [.data]) { result in
            busy = true
            Task {
                defer { busy = false }
                do {
                    guard visitID == store.core.visitID else { return }
                    try await core.attach(to: item, url: result.get())
                    guard visitID == store.core.visitID else { return }
                    await store.reload()
                } catch { self.error = error.localizedDescription }
            }
        }
        .fileExporter(isPresented: $exporting, document: transfer,
                      contentType: UTType(filenameExtension: (filename as NSString).pathExtension) ?? .data,
                      defaultFilename: filename) { result in
            if case let .failure(error) = result { self.error = error.localizedDescription }
            transfer = nil
        }
    }

    private func export(_ file: Attachment) {
        busy = true
        Task {
            defer { busy = false }
            guard visitID == store.core.visitID else { return }
            do {
                transfer = FileCopy(data: try await store.fileData(file))
                filename = file.name
                exporting = true
            } catch { self.error = error.localizedDescription }
        }
    }

    @ViewBuilder private func history(_ item: Item) -> some View {
        let older = item.conflicts.filter { $0.field == "notes" || $0.field == "title" }
        if !older.isEmpty {
            Section {
                DisclosureGroup(String(localized: "Earlier versions")) {
                    ForEach(older.indices.reversed(), id: \.self) { index in
                        Text(older[index].value.string ?? "").textSelection(.enabled)
                    }
                }
            }
        }
    }

    // Actions may be queued while another window is switching accounts.
    // Imported tasks can have the same ID and fields in both libraries.
    private func edit(_ item: Item, _ fields: Changes) async throws {
        guard visitID == store.core.visitID else { throw CancellationError() }
        try await store.edit(item, fields)
    }

    private func set(_ item: Item, _ fields: Changes) {
        Task {
            do { try await edit(item, fields) }
            catch { self.error = error.localizedDescription }
        }
    }

    private func save() {
        guard !saving, !busy, !addingStep, draft.canSave(in: current) else { return }
        var fields = draft.changes
        if let date = draft.reminder, fields["remind"] != nil && date <= .now {
            error = String(localized: "Choose a future reminder time.")
            return
        }
        if !draft.newStep.trimmed.isEmpty {
            fields["step:" + UUID().uuidString] = .step(Step(title: draft.newStep.trimmed))
        }
        guard !fields.isEmpty else { saved(); return }
        saving = true
        let original = draft.original
        Task {
            defer { saving = false }
            do {
                if fields["remind"] != nil && draft.reminder != nil && !store.testing {
                    _ = try await Reminders.shared.allow()
                }
                try await edit(original, fields)
                saved()
            } catch {
                self.error = error.localizedDescription
                await store.reload()
            }
        }
    }
}

#if os(macOS)
// Keep the symbol inside the button's hit area, not in an outer layout frame.
private struct EditorIconLabel: LabelStyle {
    func makeBody(configuration: Configuration) -> some View {
        Label(configuration)
            .labelStyle(.iconOnly)
            .frame(width: TaskColumns.control, height: TaskColumns.control)
            .contentShape(Rectangle())
    }
}

// Use the same symbol and text columns as the checkbox, steps and schedule.
private struct EditorRowLabel: LabelStyle {
    func makeBody(configuration: Configuration) -> some View {
        HStack(spacing: TaskColumns.spacing) {
            configuration.icon.frame(width: TaskColumns.control)
            configuration.title
        }
    }
}
#endif
