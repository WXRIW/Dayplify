import SwiftUI

extension Scope {
    func customList(in data: Snapshot) -> Item? {
        guard case let .list(id) = self else { return nil }
        return data.lists.first { $0.id == id && !$0.deleted }
    }

    func title(in data: Snapshot) -> String {
        switch self {
        case .today: return String(localized: "My Day")
        case .important: return String(localized: "Important")
        case .planned: return String(localized: "Planned")
        case .all: return String(localized: "All")
        case .completed: return String(localized: "Completed")
        case .trash: return String(localized: "Recently Deleted")
        case .inbox, .list: return data.listName(listID)
        }
    }

    var symbol: String {
        switch self {
        case .today: return "sun.max"
        case .important: return "star"
        case .planned: return "calendar"
        case .all: return "square.stack"
        case .completed: return "checkmark.circle"
        case .trash: return "trash"
        case .inbox: return "tray"
        case .list: return "list.bullet"
        }
    }

    var tint: Color {
        switch self {
        case .today: return .orange
        case .important: return .pink
        case .planned: return .teal
        case .all: return .indigo
        case .completed: return .green
        case .trash: return .secondary
        case .inbox, .list: return .accentColor
        }
    }
}

struct WorkspaceView: View {
    @EnvironmentObject private var store: Library
    @Environment(\.scenePhase) private var phase
    @State private var showSettings = false

    var body: some View {
        // Reset navigation, open sheets, drafts and import previews in every window.
        WorkspaceContent(showSettings: $showSettings, visitID: store.core.visitID)
            .id(store.core.visitID)
            .sheet(isPresented: $showSettings) { SettingsView().id(store.core.visitID) }
            .task(id: phase) {
                if phase == .active { await store.monitor() }
            }
    }
}

private struct NameRequest {
    let kind: ItemKind
    let item: Item?
    let parent: String?
    var error: String?

    var prompt: String {
        if kind == .group {
            return item == nil ? String(localized: "New Group") : String(localized: "Rename Group")
        }
        return item == nil ? String(localized: "New List") : String(localized: "Rename List")
    }
}

// Settings and Suggestions apply changes immediately. Closing either sheet
// should not imply there is a pending save.
struct SheetCloseAction: ToolbarContent {
    @Environment(\.dismiss) private var dismiss
    let identifier: String
    var disabled = false

    var body: some ToolbarContent {
        ToolbarItem(placement: .cancellationAction) {
            Group {
                if #available(iOS 26, macOS 26, *) {
                    Button(role: .close) { dismiss() }
                } else {
                    Button(String(localized: "Close")) { dismiss() }
                }
            }
            .disabled(disabled)
            .accessibilityIdentifier(identifier)
        }
    }
}

private struct WorkspaceContent: View {
    @EnvironmentObject private var store: Library
    @Binding var showSettings: Bool
    let visitID: UUID?
    #if os(iOS)
    @Environment(\.horizontalSizeClass) private var sizeClass
    @Environment(\.dynamicTypeSize) private var typeSize
    #else
    @State private var fitsInspector = false
    #endif
    @State private var presentInSheet = false

    @State private var columns = NavigationSplitViewVisibility.automatic
    @State private var selected: Scope? = .today
    @State private var query = ""
    @State private var editor: TaskDraft?
    @State private var naming: NameRequest?
    @State private var name = ""
    @State private var savingName = false
    @State private var collapsedGroups: Set<String> = []
    @State private var ungrouping: Item?
    @State private var deleting: Item?
    @State private var discard = false
    @State private var nextItem: Item?
    @State private var drafts: [Scope: QuickDraft] = [:]
    private var data: Snapshot { store.data }
    private var scope: Scope { selected ?? .today }

    var body: some View {
        workspace
            .alert(naming?.prompt ?? "", isPresented: Binding(get: { naming != nil },
                set: { if !$0 { naming = nil } }), presenting: naming) { request in
                TextField(request.kind == .group ? String(localized: "Group name") : String(localized: "List name"), text: $name)
                    .accessibilityIdentifier(request.kind.rawValue + "-name")
                Button(String(localized: "Cancel"), role: .cancel) {}
                Button(request.item == nil ? String(localized: "Create") : String(localized: "Save")) { saveName(request) }
                    .keyboardShortcut(.defaultAction)
                    .disabled(name.trimmed.isEmpty)
                    .accessibilityIdentifier("save-" + request.kind.rawValue)
            } message: { request in
                if let error = request.error { Text(error) }
            }
            .confirmationDialog(String(localized: "Ungroup lists?"), isPresented: Binding(get: { ungrouping != nil },
                set: { if !$0 { ungrouping = nil } }), titleVisibility: .visible, presenting: ungrouping) { group in
                Button(String(localized: "Ungroup"), role: .destructive) {
                    store.apply(group, ["deleted": .flag(true)], kind: .group)
                }
            } message: { group in
                Text(String(localized: "Lists in “\(group.title)” will return to My Lists. All tasks will be kept."))
            }
            .confirmationDialog(String(localized: "Delete list?"), isPresented: Binding(get: { deleting != nil },
                set: { if !$0 { deleting = nil } }), titleVisibility: .visible, presenting: deleting) { list in
                Button(String(localized: "Delete List and Tasks"), role: .destructive) {
                    store.apply(list, ["deleted": .flag(true)], kind: .list)
                }
            } message: { list in
                Text(String(localized: "You can restore “\(list.title)” from Recently Deleted for 30 days."))
            }
            .problem($store.issue)
            .onChange(of: selected) { _ in query = "" }
            .onChange(of: data.lists) { _ in
                if case let .list(id) = selected, !data.activeLists.contains(where: { $0.id == id }) {
                    selected = .all
                }
            }
            .onChange(of: store.openTask) { _ in showRequestedTask() }
            .onChange(of: store.ready) { _ in showRequestedTask() }
            .onOpenURL { url in
                guard url.scheme == "dayplify" else { return }
                let workspace = store.workspace
                if let name = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems?.first(where: { $0.name == "workspace" })?.value,
                   name != workspace { return }
                if url.host == "today" { selected = .today; query = "" }
                if let id = url.dayplifyTaskID {
                    Task {
                        guard visitID == store.core.visitID else { return }
                        await store.reload()
                        guard visitID == store.core.visitID else { return }
                        store.openTask = id
                    }
                }
            }
    }

    private var navigation: some View {
        let location = scope
        return NavigationSplitView(columnVisibility: $columns) {
            #if os(macOS)
            Group {
                if columns == .detailOnly {
                    sidebar
                } else {
                    sidebar.searchable(text: $query, placement: .sidebar, prompt: String(localized: "Search tasks"))
                }
            }
            .navigationSplitViewColumnWidth(min: 204, ideal: 240, max: 320)
            #else
            sidebar.navigationSplitViewColumnWidth(min: 185, ideal: typeSize.isAccessibilitySize ? 284 : 220, max: 320)
            #endif
        } detail: {
            let tasks = TasksView(scope: location, visitID: visitID, query: $query,
                quick: Binding(get: { drafts[location] ?? QuickDraft() },
                               set: { drafts[location] = $0 }),
                selection: editor?.id,
                open: requestEditor,
                settings: { showSettings = true },
                rename: { startNaming(.list, item: $0) },
                moveList: moveList,
                remove: { deleting = $0 })
            #if os(macOS)
            tasks
                .toolbar {
                    if columns == .detailOnly {
                        ToolbarItem(placement: .primaryAction) {
                            TaskSearchField(text: $query)
                                .frame(width: 180)
                        }
                    }
                }
                .frame(minWidth: MacLayout.taskMinimum)
                .onGeometryChange(for: Bool.self) { proxy in
                    MacLayout.fitsInspector(in: proxy.size.width)
                } action: { fitsInspector = $0 }
            #else
            if #available(iOS 26, *) {
                let prompt = sizeClass == .compact ? String(localized: "Search tasks, notes, and steps")
                                                   : String(localized: "Search tasks")
                tasks.searchable(text: $query, placement: .toolbar, prompt: prompt)
                    .searchToolbarBehavior(sizeClass == .compact ? .minimize : .automatic)
                    .toolbar {
                        if sizeClass == .compact {
                            // Reserve the bottom toolbar for the quick draft.
                            DefaultToolbarItem(kind: .search, placement: .topBarTrailing)
                        }
                    }
            } else {
                // The old drawer has no collapsed search button. Keep it reachable
                // when the keyboard is already up for a quick draft.
                tasks.searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always),
                                 prompt: String(localized: "Search tasks, notes, and steps"))
            }
            #endif
        }
        .navigationSplitViewStyle(.balanced)
    }

    @ViewBuilder
    private var workspace: some View {
        if #available(iOS 17, macOS 14, *) {
            navigation
                .inspector(isPresented: editorShown(!presentInSheet)) {
                    // Hidden inspectors can still contribute toolbar items to the parent.
                    if !presentInSheet {
                        detail(inInspector: true)
                            .interactiveDismissDisabled(editor?.isDirty == true)
                            #if os(macOS)
                            .inspectorColumnWidth(min: 320, ideal: MacLayout.inspectorIdeal, max: 460)
                            #else
                            .inspectorColumnWidth(min: 300, ideal: 355, max: 470)
                            #endif
                    }
                }
                .sheet(isPresented: editorShown(presentInSheet)) { editorSheet }
        } else {
            navigation.sheet(isPresented: editorShown(true)) { editorSheet }
        }
    }

    private func editorShown(_ active: Bool) -> Binding<Bool> {
        Binding(get: { active && editor != nil }, set: { if active && !$0 { requestEditor(nil) } })
    }

    private var editorSheet: some View {
        detail(inInspector: false)
            .interactiveDismissDisabled(editor?.isDirty == true)
            #if os(macOS)
            .frame(minWidth: 380, idealWidth: 440, maxWidth: 560, minHeight: 380, idealHeight: 560)
            #endif
    }

    @ViewBuilder
    private func detail(inInspector: Bool) -> some View {
        if let snapshot = editor {
            // SwiftUI can read the outgoing sheet during its dismissal animation.
            // Keep that view tied to its own item and ignore writes after dismissal.
            let draft = Binding<TaskDraft>(
                get: { editor?.id == snapshot.id ? (editor ?? snapshot) : snapshot },
                set: { if editor?.id == snapshot.id { editor = $0 } })
            TaskEditor(draft: draft, visitID: visitID, inInspector: inInspector, cancel: {
                if editor?.id == snapshot.id { requestEditor(nil) }
            }, saved: {
                if editor?.id == snapshot.id { editor = nil }
            })
                .id(snapshot.id)
                .confirmationDialog(String(localized: "Discard unsaved changes?"), isPresented: $discard, titleVisibility: .visible) {
                    Button(String(localized: "Discard Changes"), role: .destructive) { editor = nextItem.map(TaskDraft.init) }
                    Button(String(localized: "Keep Editing"), role: .cancel) { nextItem = nil }
                }
        }
    }

    private func requestEditor(_ item: Item?) {
        if let current = editor, current.id == item?.id { return }
        // Choose one presenter per edit. Resizing, rotation and the inspector itself
        // can change the available space while a draft still has unsaved changes.
        if editor == nil, item != nil {
            #if os(iOS)
            presentInSheet = sizeClass != .regular
            #else
            presentInSheet = !fitsInspector
            #endif
        }
        if editor?.isDirty == true {
            nextItem = item
            discard = true
        } else {
            editor = item.map(TaskDraft.init)
        }
    }

    private func showRequestedTask() {
        guard store.ready, let id = store.openTask else { return }
        store.openTask = nil
        if let task = data.activeTasks.first(where: { $0.id == id }) {
            selected = task.inDay(store.today) ? .today : .all
            query = ""
            requestEditor(task)
        }
    }

    @ViewBuilder private var sidebar: some View {
        let tasks = data.activeTasks
        let openCounts = data.openCounts
        let hierarchy = data.listHierarchy
        let deleted = data.lists.filter { $0.recentlyDeleted() }.count +
                      data.tasks.filter { $0.recentlyDeleted() }.count
        let list = List(selection: $selected) {
            Section {
                ForEach(Scope.smart) { scope in
                    let count = tasks.filter {
                        scope.matches($0, today: store.today) && (!$0.done || scope == .completed)
                    }.count
                    link(scope, count: count)
                }
                #if os(macOS)
                link(.trash, count: deleted)
                #endif
            }
            Section(String(localized: "My Lists")) {
                destination(.inbox, count: openCounts["inbox"] ?? 0)
                ForEach(hierarchy.groups) { group in
                    groupRow(group, lists: hierarchy.members[group.id] ?? [], groups: hierarchy.groups, counts: openCounts)
                }
                ForEach(hierarchy.members[nil] ?? []) { list in
                    listRow(list, groups: hierarchy.groups, count: openCounts[list.id] ?? 0)
                }
            }
            #if os(iOS)
            Section { link(.trash, count: deleted) }
            #endif
        }
        .listStyle(.sidebar)
        #if os(macOS)
        let desktopList = list.environment(\.defaultMinListRowHeight, 34)
        if #available(macOS 26, *) {
            desktopList.safeAreaBar(edge: .bottom, spacing: 0) { sidebarFooter }
                .scrollEdgeEffectStyle(.hard, for: .bottom)
        } else {
            desktopList.safeAreaInset(edge: .bottom, spacing: 0) {
                VStack(spacing: 0) {
                    Divider()
                    sidebarFooter
                }
                .background(.bar)
            }
        }
        #else
        list
        .navigationTitle(store.login?.username ?? "Dayplify")
        .toolbar {
            ToolbarItemGroup(placement: .bottomBar) {
                newListButton.labelStyle(.titleAndIcon)
                newGroupButton
                Spacer()
                Button { showSettings = true } label: {
                    Label(String(localized: "Settings"), systemImage: store.syncIssue == nil ? "gearshape" : "exclamationmark.icloud")
                }
                .help(store.status)
            }
        }
        #endif
    }

    #if os(macOS)
    // Match the icon centers and leading text edge of the sidebar's list rows.
    private enum FooterLayout {
        static let leading: CGFloat = 14
        static let trailing: CGFloat = 8
        static let iconWidth: CGFloat = 30
        static let gap: CGFloat = 3
    }

    private var sidebarFooter: some View {
        VStack(spacing: 0) {
            HStack(spacing: 6) {
                newListButton
                newGroupButton
            }
            .buttonStyle(.borderless)
            .frame(minHeight: 40)
            .padding(.leading, FooterLayout.leading)
            .padding(.trailing, FooterLayout.trailing)
            Divider().padding(.horizontal, 10)
            Group {
                if #available(macOS 14, *) {
                    SettingsLink { accountLabel }
                } else {
                    Button { showSettings = true } label: { accountLabel }
                }
            }
            .buttonStyle(.plain)
            .help(String(localized: "Settings and Import"))
            .accessibilityIdentifier("workspace-settings")
        }
    }

    private var accountLabel: some View {
        HStack(spacing: FooterLayout.gap) {
            Image(systemName: store.connected ? "person.fill" : "internaldrive.fill")
                .foregroundStyle(Color.accentColor)
                .frame(width: 26, height: 26)
                .background(Color.accentColor.opacity(0.12), in: Circle())
                .frame(width: FooterLayout.iconWidth)
            VStack(alignment: .leading, spacing: 2) {
                Text(store.login?.username ?? String(localized: "Offline workspace"))
                    .fontWeight(.medium)
                Text(store.accountIssue ?? store.status)
                    .font(.subheadline).foregroundStyle(.secondary)
            }
            .lineLimit(1)
            .frame(maxWidth: .infinity, alignment: .leading)
            Group {
                if store.accountIssue != nil || store.syncIssue != nil {
                    Image(systemName: "exclamationmark.icloud").foregroundStyle(.orange)
                } else {
                    Image(systemName: "gearshape").foregroundStyle(.secondary)
                }
            }
            .frame(width: FooterLayout.iconWidth)
        }
        .padding(.leading, FooterLayout.leading)
        .padding(.trailing, FooterLayout.trailing)
        .padding(.vertical, 10)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
        .accessibilityHint(Text(String(localized: "Settings and Import")))
    }
    #endif

    private var newListButton: some View {
        Button { startNaming(.list) } label: {
            #if os(macOS)
            HStack(spacing: FooterLayout.gap) {
                Image(systemName: "plus").frame(width: FooterLayout.iconWidth)
                Text(String(localized: "New List"))
            }
            .frame(maxWidth: .infinity, minHeight: 32, alignment: .leading)
            .contentShape(Rectangle())
            #else
            Label(String(localized: "New List"), systemImage: "plus")
            #endif
        }
        .keyboardShortcut("n", modifiers: [.command, .shift])
        .help(String(localized: "New List"))
        .accessibilityIdentifier("new-list")
    }

    private var newGroupButton: some View {
        Button { startNaming(.group) } label: {
            Label(String(localized: "New Group"), systemImage: "folder.badge.plus")
                #if os(macOS)
                .frame(width: FooterLayout.iconWidth, height: 32)
                .contentShape(Rectangle())
                #endif
        }
        .labelStyle(.iconOnly)
        .help(String(localized: "Create a new group"))
        .accessibilityIdentifier("new-group")
    }

    private func startNaming(_ kind: ItemKind, item: Item? = nil, parent: String? = nil) {
        guard !savingName else { return }
        name = item?.title ?? ""
        naming = NameRequest(kind: kind, item: item, parent: parent)
    }

    private func saveName(_ request: NameRequest) {
        guard !savingName, let title = name.editedTitle(from: request.item?.title ?? ""), !title.isEmpty else { return }
        savingName = true
        Task {
            defer { savingName = false }
            guard visitID == store.core.visitID else { return }
            do {
                var changes: Changes = ["title": .text(title)]
                if let parent = request.parent { changes["group"] = .text(parent) }
                let id = try await store.edit(request.item, changes, kind: request.kind)
                if request.kind == .list, request.item == nil {
                    if let parent = request.parent { collapsedGroups.remove(parent) }
                    query = ""
                    selected = .list(id)
                }
            } catch {
                guard visitID == store.core.visitID else { return }
                // The alert dismissed on Save. Reopen with the entered text
                // and the original revision so retry cannot overwrite a peer.
                var retry = request
                retry.error = error.localizedDescription
                naming = retry
                await store.reload()
            }
        }
    }

    private func groupRow(_ group: Item, lists: [Item], groups: [Item], counts: [String: Int]) -> some View {
        let expanded = Binding(get: { !collapsedGroups.contains(group.id) }, set: { show in
            if show { collapsedGroups.remove(group.id) }
            else { collapsedGroups.insert(group.id) }
        })
        return DisclosureGroup(isExpanded: expanded) {
            if lists.isEmpty {
                Button { startNaming(.list, parent: group.id) } label: {
                    Label(String(localized: "New List in Group"), systemImage: "plus")
                }
                .accessibilityIdentifier("new-list-in-group-" + group.title)
            }
            ForEach(lists) { list in
                listRow(list, groups: groups, count: counts[list.id] ?? 0)
            }
        } label: {
            Label(group.title, systemImage: "folder")
                .lineLimit(1)
                #if os(macOS)
                .help(group.title)
                #endif
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
                .accessibilityIdentifier("list-group-" + group.title)
                .contextMenu {
                    Button { startNaming(.list, parent: group.id) } label: {
                        Label(String(localized: "New List in Group"), systemImage: "plus")
                    }
                    Button { startNaming(.group, item: group) } label: {
                        Label(String(localized: "Rename Group"), systemImage: "pencil")
                    }
                    Button(role: .destructive) { ungrouping = group } label: {
                        Label(String(localized: "Ungroup"), systemImage: "folder.badge.minus")
                    }
                }
                .dropDestination(for: String.self) { values, _ in
                    guard visitID == store.core.visitID, let value = values.first,
                          let list = data.activeLists.first(where: { value == $0.dragToken(.list) })
                    else { return false }
                    moveList(list, group.id)
                    return true
                }
        }
    }

    private func listRow(_ list: Item, groups: [Item], count: Int) -> some View {
        destination(.list(list.id), count: count)
            .contextMenu {
                MoveListMenu(list: list, groups: groups, move: moveList)
                listActions(list)
            }
            .swipeActions(allowsFullSwipe: false) { listActions(list) }
            .draggable(list.dragToken(.list))
    }

    private func moveList(_ list: Item, _ parent: String?) {
        if let parent { collapsedGroups.remove(parent) }
        guard list.group != parent else { return }
        store.apply(list, ["group": parent.map(Value.text) ?? .null], kind: .list)
    }

    #if os(iOS)
    private struct LargeSidebarLabel: LabelStyle {
        func makeBody(configuration: Configuration) -> some View {
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                configuration.icon.frame(width: 36)
                configuration.title.fixedSize(horizontal: false, vertical: true)
            }
        }
    }
    #endif

    @ViewBuilder private func link(_ location: Scope, count: Int) -> some View {
        let list = location.customList(in: data)
        let title = list?.title ?? location.title(in: data)
        #if os(iOS)
        // A system badge follows the disclosure chevron in compact navigation.
        // Keep the count inside the link so all chevrons share the trailing edge.
        let inlineCount = sizeClass == .compact && count > 0
        #else
        let inlineCount = false
        #endif
        let label = Label {
            HStack(spacing: 8) {
                // Built-in names such as “Recently Deleted” can wrap in a narrow iPad sidebar.
                Text(list?.list_icon?.label ?? title).lineLimit(list == nil ? 2 : 1)
                if inlineCount {
                    Spacer(minLength: 0)
                    Text(count, format: .number).monospacedDigit().foregroundStyle(.secondary).fixedSize()
                }
            }
        } icon: {
            if let icon = list?.list_icon {
                Text(icon.emoji)
            } else {
                Image(systemName: location.symbol).foregroundStyle(location.tint)
            }
        }
        .accessibilityLabel(Text(title))
        #if os(iOS)
        if sizeClass == .regular {
            // Standalone sidebar entries don't inherit a Scope from ForEach.
            // Select the detail directly while both columns are visible.
            Button { selected = location } label: {
                Group {
                    if typeSize.isAccessibilitySize {
                        label.labelStyle(LargeSidebarLabel())
                    } else {
                        label
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .badge(count)
            .tag(location)
            .id(location)
        } else {
            NavigationLink(value: location) {
                if inlineCount {
                    label.accessibilityValue(Text(count, format: .number))
                } else {
                    label
                }
            }
        }
        #else
        NavigationLink(value: location) { label }
            .badge(count)
            .help(title)
            .id(location)
        #endif
    }

    private func destination(_ location: Scope, count: Int) -> some View {
        link(location, count: count)
            .dropDestination(for: String.self) { values, _ in
                guard visitID == store.core.visitID, let value = values.first,
                      let item = data.activeTasks.first(where: { value == $0.dragToken(.task) })
                else { return false }
                store.apply(item, ["list": .text(location.listID)])
                return true
            }
    }

    @ViewBuilder private func listActions(_ list: Item) -> some View {
        Button { startNaming(.list, item: list) } label: { Label(String(localized: "Rename List"), systemImage: "pencil") }
        Button(role: .destructive) { deleting = list } label: { Label(String(localized: "Delete"), systemImage: "trash") }
    }
}

struct MoveListMenu: View {
    let list: Item
    let groups: [Item]
    let move: (Item, String?) -> Void

    var body: some View {
        if !groups.isEmpty {
            Menu {
                ForEach(groups) { group in
                    Button(group.title) { move(list, group.id) }
                        .disabled(list.group == group.id)
                }
                if groups.contains(where: { $0.id == list.group }) {
                    Divider()
                    Button(String(localized: "Remove from Group")) { move(list, nil) }
                }
            } label: {
                Label(String(localized: "Move to Group"), systemImage: "folder")
            }
        }
    }
}
