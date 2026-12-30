import SwiftUI

struct QuickDraft: Equatable {
    // A new draft may have the same title and date as the pending save.
    // Include actual edits in the equality check used by add().
    private var revision: UUID?
    var title = "" {
        didSet { if !title.utf8.elementsEqual(oldValue.utf8) { revision = UUID() } }
    }
    var due: String? {
        didSet { if due != oldValue { revision = UUID() } }
    }
}

private enum SortOrder: String, CaseIterable {
    case newest = "Date added", deadline = "Sort by due date", title = "Title", star = "Importance"

    func sorted(_ tasks: [Item]) -> [Item] {
        tasks.sorted { a, b in
            switch self {
            case .deadline where a.due != b.due: return (a.due ?? "~") < (b.due ?? "~")
            case .title where a.title != b.title: return a.title.localizedStandardCompare(b.title) == .orderedAscending
            case .star where a.star != b.star: return a.star
            default: return (a.created, a.id) > (b.created, b.id)
            }
        }
    }
}

struct TasksView: View {
    @EnvironmentObject private var store: Library
    #if os(iOS)
    @Environment(\.horizontalSizeClass) private var sizeClass
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.isSearching) private var searchActive
    #else
    @Environment(\.colorScheme) private var scheme
    #endif
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
    @Environment(\.colorSchemeContrast) private var contrast
    let scope: Scope
    let visitID: UUID?
    @Binding var query: String
    @Binding var quick: QuickDraft
    let selection: String?
    let open: (Item?) -> Void
    let settings: () -> Void
    let rename: (Item) -> Void
    let moveList: (Item, String?) -> Void
    let remove: (Item) -> Void

    @State private var order = SortOrder.newest
    @State private var completedExpanded = true
    @State private var showSuggestions = false
    @State private var adding = false
    @State private var calendarOpen = false
    @FocusState private var focused: Bool
    private var data: Snapshot { store.data }
    private var searching: Bool { !query.trimmed.isEmpty }
    private var trash: Bool { !searching && scope == .trash }
    private var title: String { searching ? String(localized: "Search Results") : scope.title(in: data) }

    private var canAdd: Bool {
        #if os(iOS)
        // Compact search can take over the bottom bar. On iPad the field stays
        // at the top and has no Cancel button, so clearing it must restore the draft.
        if sizeClass == .compact && searchActive { return false }
        #endif
        return scope.canAdd && !searching
    }

    #if os(iOS)
    // On older iPhones the system toolbar stays behind the software keyboard.
    // Use the column's keyboard-aware inset there, just as on iPad.
    private var usesBottomToolbar: Bool {
        if #available(iOS 26, *) { return sizeClass == .compact }
        return false
    }

    private var titleMode: NavigationBarItem.TitleDisplayMode {
        if #available(iOS 26, *) { return .automatic }
        // The large navigation title truncates “Recently Deleted” on older iPhones.
        return sizeClass == .compact && typeSize.isAccessibilitySize && trash ? .inline : .automatic
    }
    #endif

    var body: some View {
        #if os(iOS)
        if usesBottomToolbar {
            taskList.toolbar {
                if canAdd {
                    ToolbarItemGroup(placement: .bottomBar) { composer }
                }
            }
        } else {
            column
        }
        #else
        column
            .frame(maxWidth: 1080)
            .frame(maxWidth: .infinity)
            .toolbarBackground(.hidden, for: .windowToolbar)
            .background {
                Color(nsColor: .windowBackgroundColor)
                    .overlay {
                        if contrast == .standard {
                            LinearGradient(colors: [listTint.opacity(scheme == .dark ? 0.24 : 0.14),
                                                    listTint.opacity(0.04)],
                                           startPoint: .top, endPoint: .bottom)
                        }
                    }
                    .ignoresSafeArea(edges: .vertical)
            }
        #endif
    }

    @ViewBuilder private var column: some View {
        #if os(macOS)
        if #available(macOS 26, *) {
            taskList.safeAreaBar(edge: .bottom) { entryBar }
        } else {
            // Older scroll views have no edge effect. End the list above the input.
            VStack(spacing: 0) {
                taskList
                entryBar
            }
        }
        #else
        // The system bottom toolbar spans the entire iPad window, including the sidebar.
        if #available(iOS 26, *) {
            taskList.safeAreaBar(edge: .bottom) { entryBar }
        } else {
            taskList.safeAreaInset(edge: .bottom, spacing: 0) { entryBar.background(.bar) }
        }
        #endif
    }

    @ViewBuilder private var entryBar: some View {
        if canAdd {
            #if os(macOS)
            desktopEntry
                .padding(.horizontal, 20)
                .padding(.top, 8)
                .padding(.bottom, 18)
            #else
            if #available(iOS 26, *) {
                let controls = HStack(spacing: 4) { composer }
                    .textFieldStyle(.plain)
                    .padding(.horizontal, 4)
                    .frame(minHeight: 50)
                capsuleEntry(controls)
                    .padding(.horizontal, 16)
                    .padding(.vertical, 10)
            } else {
                Group {
                    if sizeClass == .compact && typeSize.isAccessibilitySize {
                        // Give the title and the date separate lines on narrow
                        // screens. The actions stay put when the date changes.
                        VStack(spacing: 4) {
                            HStack(spacing: TaskColumns.spacing) { newButton; titleField }
                            HStack { dueMenu; Spacer(minLength: 4); addButton }
                        }
                    } else {
                        HStack(spacing: TaskColumns.spacing) { composer }
                    }
                }
                .textFieldStyle(.roundedBorder)
                .padding(.horizontal, 16)
                .padding(.vertical, 8)
            }
            #endif
        }
    }

    private var taskList: some View {
        let tasks = order.sorted(data.items(in: scope, today: store.today, search: query))
        let pending = tasks.filter { !$0.done }
        let done = tasks.filter(\.done)
        let lists = trash ? data.lists.filter { $0.recentlyDeleted() } : []
        let selectedTask = Binding<String?>(get: { selection }, set: { id in
            if id != selection { open(tasks.first { $0.id == id }) }
        })
        let list = List(selection: selectedTask) {
            if trash {
                if !lists.isEmpty {
                    Section(String(localized: "List")) {
                        ForEach(lists) { list in restoreRow(list, list: true) }
                    }
                }
                if !tasks.isEmpty {
                    Section(String(localized: "Tasks")) {
                        ForEach(tasks) { task in restoreRow(task, list: false) }
                    }
                }
            } else {
                #if os(macOS)
                ForEach(pending) { task in row(task) }
                let grouped = scope != .completed && !searching
                if grouped && !done.isEmpty { completedButton(done.count) }
                if !grouped || completedExpanded {
                    ForEach(done) { task in row(task) }
                }
                #else
                Section {
                    ForEach(pending) { task in row(task) }
                } header: {
                    if scope == .today && !searching {
                        HStack(spacing: TaskColumns.spacing) {
                            Image(systemName: "sun.max.fill")
                                .foregroundStyle(.orange)
                                .frame(minWidth: TaskColumns.control)
                            ViewThatFits(in: .horizontal) {
                                Text(Date.now, format: .dateTime.month().day().weekday(.wide))
                                Text(Date.now, format: .dateTime.month().day().weekday(.abbreviated))
                                Text(Date.now, format: .dateTime.month().day())
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            if !tasks.isEmpty {
                                Text("\(done.count) / \(tasks.count)").monospacedDigit()
                                    .frame(minWidth: TaskColumns.control)
                                    .fixedSize(horizontal: true, vertical: false)
                                    .accessibilityLabel(String(localized: "\(done.count.formatted()) of \(tasks.count.formatted()) completed"))
                            }
                        }
                        .font(.subheadline).foregroundStyle(.secondary).textCase(nil)
                        .listRowInsets(TaskColumns.rowInsets(vertical: 10))
                    }
                }
                if !done.isEmpty {
                    if scope == .completed || searching {
                        ForEach(done) { task in row(task) }
                    } else {
                        Section {
                            completedButton(done.count)
                            if completedExpanded { ForEach(done) { task in row(task) } }
                        }
                    }
                }
                #endif
            }
        }
        #if os(iOS)
        .listStyle(.insetGrouped)
        .scrollDismissesKeyboard(.interactively)
        #else
        .listStyle(.inset)
        .scrollContentBackground(.hidden)
        .padding(.horizontal, 10)
        #endif
        .overlay {
            if !store.ready {
                ProgressView()
            } else if tasks.isEmpty && lists.isEmpty {
                #if os(iOS)
                // With the software keyboard up, the centered empty state
                // can cover the date header, especially at larger text sizes.
                if !focused || !canAdd {
                    emptyState.allowsHitTesting(false)
                }
                #else
                emptyState.allowsHitTesting(false)
                #endif
            }
        }
        .refreshable { await store.activate() }

        return Group {
            #if os(macOS)
            VStack(spacing: 0) {
                desktopHeader(completed: done.count, total: tasks.count)
                list
            }
            #else
            list
            #endif
        }
        .navigationTitle(title)
        #if os(iOS)
        .navigationBarTitleDisplayMode(titleMode)
        #endif
        .toolbar {
            #if os(macOS)
            if #available(macOS 26, *) {
                ToolbarSpacer(.flexible, placement: .primaryAction)
            }
            #endif
            if scope == .today && !searching {
                ToolbarItem(placement: .primaryAction) {
                    Button { showSuggestions = true } label: {
                        Label(String(localized: "Suggestions"), systemImage: "lightbulb")
                    }
                    .help(String(localized: "Choose tasks for today from other lists"))
                    .accessibilityIdentifier("list-suggestions")
                }
            }
            ToolbarItem(placement: .primaryAction) {
                #if os(macOS)
                if #available(macOS 26, *) {
                    actions.menuIndicator(.hidden)
                } else {
                    actions
                }
                #else
                actions
                #endif
            }
        }
        .sheet(isPresented: $showSuggestions) { Suggestions() }
    }

    #if os(macOS)
    private var listTint: Color {
        if searching { return .accentColor }
        switch scope {
        case .today, .all: return Color(red: 0.36, green: 0.44, blue: 0.75)
        case .important: return .purple
        default: return scope.tint
        }
    }

    private func desktopHeader(completed: Int, total: Int) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            HStack(spacing: 12) {
                Text(title)
                    .font(.system(size: 25, weight: .bold))
                    .lineLimit(1)
                    .help(title)
                    .accessibilityAddTraits(.isHeader)
                    .accessibilityIdentifier("list-title")
                Spacer(minLength: 0)
                if canAdd && total > 0 {
                    HStack(spacing: 8) {
                        ZStack {
                            Circle().stroke(listTint.opacity(0.18), lineWidth: 3)
                            Circle().trim(from: 0, to: CGFloat(completed) / CGFloat(total))
                                .stroke(listTint, style: StrokeStyle(lineWidth: 3, lineCap: .round))
                                .rotationEffect(.degrees(-90))
                        }
                        .frame(width: 18, height: 18)
                        Text("\(completed) / \(total)").monospacedDigit()
                    }
                    .fixedSize()
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(String(localized: "\(completed.formatted()) of \(total.formatted()) completed"))
                }
            }
            if scope == .today && !searching {
                HStack(spacing: TaskColumns.spacing) {
                    Image(systemName: "sun.max.fill")
                        .frame(width: TaskColumns.control)
                        .foregroundStyle(.orange)
                    Text(Date.now, format: .dateTime.month(.wide).day().weekday(.wide))
                        .foregroundStyle(.secondary)
                }
                .padding(.leading, TaskColumns.spacing)
                .lineLimit(1)
            }
        }
        .padding(.horizontal, 20)
        .padding(.top, 10)
        .padding(.bottom, 6)
    }

    @ViewBuilder private var desktopEntry: some View {
        let controls = HStack(spacing: TaskColumns.spacing) { composer }
            .buttonStyle(.borderless)
            .textFieldStyle(.plain)
            .padding(.horizontal, TaskColumns.spacing)
            .frame(minHeight: 46)
        if #available(macOS 26, *) {
            capsuleEntry(controls)
        } else {
            let shape = RoundedRectangle(cornerRadius: 10)
            controls
                .background(Color(nsColor: .controlBackgroundColor), in: shape)
                .overlay { focusRing(shape) }
        }
    }
    #endif

    @available(iOS 26, macOS 26, *)
    @ViewBuilder private func capsuleEntry(_ controls: some View) -> some View {
        let shape = Capsule()
        if !reduceTransparency && contrast == .standard {
            controls
                .glassEffect(.regular, in: shape)
                .overlay { if focused { focusRing(shape) } }
        } else {
            controls
                .background(.background, in: shape)
                .overlay { focusRing(shape) }
        }
    }

    private func focusRing(_ shape: some InsettableShape) -> some View {
        #if os(macOS)
        let border = Color(nsColor: .separatorColor)
        #else
        let border = Color(uiColor: .separator)
        #endif
        return shape
            .strokeBorder(focused ? Color.accentColor : border,
                          lineWidth: focused ? 2 : 1)
            .allowsHitTesting(false)
    }

    // DisclosureGroup indents its children, shifting the toggles and task titles.
    private func completedButton(_ count: Int) -> some View {
        let chevron = Image(systemName: completedExpanded ? "chevron.down" : "chevron.forward")
            .font(.caption.bold())
            .accessibilityHidden(true)
        return Button { completedExpanded.toggle() } label: {
            HStack(spacing: TaskColumns.spacing) {
                #if os(macOS)
                chevron.frame(width: TaskColumns.control)
                #endif
                Text(String(localized: "Completed  \(count.formatted())"))
                    .font(.headline)
                #if os(iOS)
                Spacer(minLength: 0)
                chevron.foregroundStyle(.secondary)
                #endif
            }
            .frame(maxWidth: .infinity, minHeight: max(30, TaskColumns.control), alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityValue(completedExpanded ? String(localized: "Expanded") : String(localized: "Collapsed"))
        #if os(macOS)
        .padding(.horizontal, TaskColumns.cardInset)
        .padding(.top, 6)
        .listRowInsets(EdgeInsets())
        .listRowSeparator(.hidden)
        #else
        .listRowInsets(EdgeInsets(top: 0, leading: TaskColumns.textInset, bottom: 0, trailing: TaskColumns.textInset))
        #endif
        .accessibilityIdentifier("completed-group")
    }

    private var actions: some View {
        Menu {
            if !trash {
                Picker(String(localized: "Sort by"), selection: $order) {
                    ForEach(SortOrder.allCases, id: \.self) { Text(LocalizedStringKey($0.rawValue)).tag($0) }
                }.pickerStyle(.menu)
            }
            if !searching, let list = scope.customList(in: data) {
                Button { rename(list) } label: { Label(String(localized: "Rename List"), systemImage: "pencil") }
                MoveListMenu(list: list, groups: data.activeGroups, move: moveList)
                Button(role: .destructive) { remove(list) } label: { Label(String(localized: "Delete List"), systemImage: "trash") }
            }
            if store.connected {
                Button {
                    Task {
                        guard visitID == store.core.visitID else { return }
                        await store.syncIfNeeded(force: true)
                    }
                } label: {
                    Label(String(localized: "Sync Now"), systemImage: "arrow.triangle.2.circlepath")
                }.disabled(store.syncing)
            }
            #if os(macOS)
            if #available(macOS 14, *) {
                SettingsLink { Label(String(localized: "Settings and Import"), systemImage: "gearshape") }
            } else {
                settingsButton
            }
            #else
            settingsButton
            #endif
        } label: {
            if #available(iOS 26, macOS 26, *) {
                Label(String(localized: "More"), systemImage: "ellipsis")
            } else {
                Label(String(localized: "More"), systemImage: "ellipsis.circle")
            }
        }
        .help(String(localized: "More"))
        .accessibilityIdentifier("list-menu")
    }

    private var settingsButton: some View {
        Button(action: settings) { Label(String(localized: "Settings and Import"), systemImage: "gearshape") }
    }

    private func row(_ task: Item) -> some View {
        TaskRow(task: task, scope: searching ? .all : scope, selected: selection == task.id, open: { open(task) })
            #if os(macOS)
            .modifier(DesktopTaskRow(selected: selection == task.id))
            #else
            .listRowInsets(taskInsets)
            #endif
            .tag(task.id)
            .draggable(task.dragToken(.task))
    }

    #if os(iOS)
    private var taskInsets: EdgeInsets {
        typeSize.isAccessibilitySize
            ? EdgeInsets(top: 12, leading: TaskColumns.textInset, bottom: 6, trailing: TaskColumns.textInset)
            : TaskColumns.rowInsets(vertical: 5)
    }
    #endif

    @ViewBuilder private func restoreRow(_ item: Item, list: Bool) -> some View {
        let parentDeleted = !list && data.lists.contains { $0.id == item.list && $0.deleted }
        let symbol = Group {
            if list, let icon = item.list_icon { Text(icon.emoji) }
            else { Image(systemName: list ? "list.bullet" : "doc.text").foregroundStyle(.secondary) }
        }
        .frame(minWidth: TaskColumns.control)
        let summary = VStack(alignment: .leading, spacing: 3) {
            Text(item.list_icon?.label ?? item.title)
                #if os(macOS)
                .lineLimit(3)
                #endif
            if parentDeleted { Text(String(localized: "Restore the list first")).font(.caption).foregroundStyle(.secondary) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        let restore = Button {
            store.apply(item, ["deleted": .flag(false)], kind: list ? .list : .task)
        } label: {
            Text(String(localized: "Restore"))
                #if os(iOS)
                .frame(minWidth: 44, minHeight: 44)
                .contentShape(Rectangle())
                #endif
        }
        .buttonStyle(.borderless)
        .disabled(parentDeleted)
        #if os(macOS)
        HStack(spacing: TaskColumns.spacing) {
            symbol
            summary
            restore.fixedSize()
        }
        .modifier(DesktopTaskRow(selected: false))
        #else
        Group {
            if typeSize.isAccessibilitySize {
                VStack(alignment: .leading, spacing: 4) {
                    summary
                    HStack { symbol; Spacer(); restore }
                }
            } else {
                HStack(spacing: TaskColumns.spacing) {
                    symbol
                    summary
                    restore.fixedSize().padding(.trailing, 10)
                }
            }
        }
        .listRowInsets(taskInsets)
        #endif
    }

    private var emptyMessage: (title: String, detail: String) {
        if searching { return (String(localized: "No tasks found"), String(localized: "Try another search.")) }
        switch scope {
        case .today: return (String(localized: "Focus on your day"), String(localized: "Get things done with My Day, a list that refreshes every day."))
        case .important: return (String(localized: "Important tasks"), String(localized: "Try starring some tasks to see them here."))
        case .planned: return (String(localized: "Planned tasks"), String(localized: "Tasks with due dates or reminders show up here."))
        case .all: return (String(localized: "All tasks"), String(localized: "All your incomplete tasks show up here."))
        case .completed: return (String(localized: "Completed tasks"), String(localized: "All your completed tasks show up here."))
        case .inbox: return (String(localized: "Unsorted tasks"), String(localized: "Tasks show up here if they aren’t part of any lists you’ve created."))
        case .trash: return (String(localized: "No recently deleted items"), String(localized: "You can restore deleted tasks and lists for 30 days."))
        case .list: return (String(localized: "This list is empty"), String(localized: "Add your first task below."))
        }
    }

    @ViewBuilder private var emptyState: some View {
        let message = emptyMessage
        let label = Label {
            Text(message.title)
        } icon: {
            if searching {
                Image(systemName: "magnifyingglass")
            } else if let icon = scope.customList(in: data)?.list_icon {
                Text(icon.emoji)
            } else {
                Image(systemName: scope.symbol)
            }
        }
        if #available(iOS 17, macOS 14, *) {
            if searching {
                ContentUnavailableView.search(text: query)
            } else {
                ContentUnavailableView { label } description: { Text(message.detail) }
            }
        } else {
            VStack {
                label.font(.headline)
                Text(message.detail).foregroundStyle(.secondary)
            }
            .multilineTextAlignment(.center).padding()
        }
    }

    // The system toolbar supplies its own hit area.
    @ViewBuilder private func entryControl<Content: View>(@ViewBuilder label: () -> Content) -> some View {
        #if os(iOS)
        if !usesBottomToolbar {
            label().frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
        } else {
            label()
        }
        #else
        label()
            .font(.system(size: 16, weight: .medium))
            .frame(minWidth: TaskColumns.control, minHeight: 30)
            .contentShape(Rectangle())
        #endif
    }

    @ViewBuilder private var composer: some View {
        newButton
        titleField
        dueMenu
        addButton
    }

    private var newButton: some View {
        Button { focused = true } label: {
            entryControl { Label(String(localized: "New Task"), systemImage: "plus") }
        }
        .keyboardShortcut("n", modifiers: .command)
        .labelStyle(.iconOnly)
        .help(String(localized: "New Task"))
        .accessibilityIdentifier("quick-new")
    }

    private var titleField: some View {
        let placeholder = scope == .planned && quick.due == nil
            ? String(localized: "Add a task due today") : String(localized: "Add a task")
        return TextField(placeholder, text: $quick.title)
            #if os(iOS)
            .frame(idealWidth: 240, maxWidth: .infinity)
            #else
            .font(.system(size: 14))
            .frame(minWidth: 80, maxWidth: .infinity)
            #endif
            .focused($focused)
            .onSubmit(add)
            .submitLabel(.done)
            .accessibilityIdentifier("quick-title")
    }

    private var addButton: some View {
        Button(action: add) {
            entryControl { Label(String(localized: "Add"), systemImage: "arrow.up.circle.fill") }
        }
        .labelStyle(.iconOnly)
        #if os(macOS)
        .imageScale(.large)
        .frame(width: TaskColumns.control)
        .help(String(localized: "Add"))
        #endif
        .accessibilityIdentifier("quick-save")
        .disabled(adding || quick.title.trimmed.isEmpty || !store.ready)
    }

    private var dueMenu: some View {
        Menu {
            Button(String(localized: "Today")) { quick.due = store.today }
            Button(String(localized: "Tomorrow")) { quick.due = Dates.day(Dates.calendar.date(byAdding: .day, value: 1, to: .now)!) }
            Button(String(localized: "Pick a date…")) { calendarOpen = true }
            if quick.due != nil { Button(String(localized: "Remove date")) { quick.due = nil } }
        } label: {
            entryControl {
                if let due = quick.due {
                    #if os(macOS)
                    Label(Dates.label(due, today: store.today), systemImage: "calendar")
                        .labelStyle(.titleAndIcon)
                        .font(.subheadline.weight(.medium))
                        .lineLimit(1).frame(maxWidth: 96)
                    #else
                    Text(Dates.label(due, today: store.today))
                        .lineLimit(1)
                        .minimumScaleFactor(0.8)
                        .frame(maxWidth: typeSize.isAccessibilitySize && !usesBottomToolbar ? nil : 100)
                    #endif
                } else {
                    Label(String(localized: "Due date"), systemImage: "calendar").labelStyle(.iconOnly)
                }
            }
        }
        #if os(macOS)
        .menuStyle(.borderlessButton)
        .menuIndicator(.hidden)
        #endif
        .fixedSize()
        .help(String(localized: "Due date"))
        .accessibilityIdentifier("quick-due")
        .popover(isPresented: $calendarOpen) {
            let calendar = Dates.dueCalendar()
            DatePicker(String(localized: "Due date"), selection: Binding(
                get: { quick.due.flatMap { Dates.date($0, in: calendar) } ?? .now },
                set: { quick.due = Dates.day($0, in: calendar); calendarOpen = false }), displayedComponents: .date)
                .environment(\.timeZone, calendar.timeZone)
                .datePickerStyle(.graphical).labelsHidden()
                .padding()
                #if os(iOS)
                .presentationDetents([.medium, .large])
                #endif
        }
    }

    private func add() {
        guard !adding, !quick.title.trimmed.isEmpty, store.ready else { return }
        let value = quick
        let location = scope
        adding = true
        Task {
            defer { adding = false }
            guard visitID == store.core.visitID else { return }
            do {
                try await store.edit(nil, location.newTask(value.title, due: value.due))
                guard visitID == store.core.visitID else { return }
                if quick == value { quick = QuickDraft() }
                focused = true
            } catch { if visitID == store.core.visitID { store.issue = error.localizedDescription } }
        }
    }
}

#if os(macOS)
private struct DesktopTaskRow: ViewModifier {
    let selected: Bool

    func body(content: Content) -> some View {
        content
            .padding(.horizontal, TaskColumns.cardInset)
            .padding(.vertical, 7)
            .frame(minHeight: 48)
            .listRowBackground(RoundedRectangle(cornerRadius: 9)
                .fill(selected ? Color.clear : Color(nsColor: .controlBackgroundColor))
                .padding(.horizontal, 10)
                .padding(.vertical, 2))
            .contentShape(Rectangle())
            .listRowInsets(EdgeInsets(top: 2, leading: 0, bottom: 2, trailing: 0))
            .listRowSeparator(.hidden)
    }
}
#endif

private struct Suggestions: View {
    @EnvironmentObject private var store: Library

    var body: some View {
        let tasks = store.data.activeTasks.filter { !$0.done && !$0.inDay(store.today) }
        NavigationStack {
            List {
                if tasks.isEmpty { Text(String(localized: "No incomplete tasks in other lists.")).foregroundStyle(.secondary) }
                ForEach(SortOrder.deadline.sorted(tasks)) { task in
                    HStack(spacing: TaskColumns.spacing) {
                        VStack(alignment: .leading, spacing: 3) {
                            Text(task.title)
                            Text(store.data.listName(task.list)).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        Button { store.apply(task, task.toggleDay(store.today)) } label: {
                            Image(systemName: "plus.circle")
                                #if os(iOS)
                                .frame(minWidth: TaskColumns.control, minHeight: 44)
                                #endif
                        }.accessibilityLabel(String(localized: "Include in My Day"))
                    }
                }
            }
            .navigationTitle(String(localized: "Suggestions"))
            .toolbar { SheetCloseAction(identifier: "suggestions-close") }
        }
        #if os(macOS)
        .frame(width: 410, height: 440)
        #endif
    }
}
