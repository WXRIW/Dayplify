const strings = {
    signIn: ["Sign in to Dayplify", "登录 Dayplify"],
    intro: ["Use your sync account to work on your tasks.", "使用同步账号登录，查看和编辑你的任务。"],
    username: ["Username", "用户名"],
    password: ["Password", "密码"],
    enter: ["Sign in", "登录"],
    signingIn: ["Signing in…", "正在登录…"],
    session: ["You’ll be signed out after 30 minutes or if you reload this page.", "登录有效期为 30 分钟。重新加载页面后需再次登录。"],
    language: ["简体中文", "English"],
    logout: ["Sign out", "退出登录"],
    account: ["Sign-in history and security", "登录记录与安全"],
    pageTitle: ["All tasks", "所有任务"],
    menu: ["Lists and views", "列表和视图"],
    refresh: ["Refresh", "刷新"],
    search: ["Search tasks", "搜索任务"],
    results: ["Search results", "搜索结果"],
    today: ["My Day", "我的一天"],
    star: ["Important", "重要"],
    planned: ["Planned", "计划内"],
    all: ["All", "全部"],
    done: ["Completed", "已完成"],
    completedCount: ["Completed ({0})", "已完成（{0}）"],
    inbox: ["Tasks", "任务"],
    trash: ["Recently Deleted", "最近删除"],
    retention: ["Recover items for up to 30 days", "删除后 30 天内可以恢复"],
    lists: ["My lists", "我的列表"],
    list: ["List", "列表"],
    containingList: ["List", "所在列表"],
    listTitle: ["List name", "列表名称"],
    newList: ["New list", "新建列表"],
    editList: ["Edit list", "编辑列表"],
    group: ["Group", "分组"],
    groupTitle: ["Group name", "组名"],
    newGroup: ["New group", "新建组"],
    newGroupTip: ["Create a new group", "创建新组"],
    newListInGroup: ["New list in “{0}”", "在“{0}”中新建列表"],
    editGroup: ["Edit group", "编辑组"],
    editNamedGroup: ["Edit group “{0}”", "编辑组“{0}”"],
    groupHint: ["To move an existing list, open it and choose Edit list.", "要移动已有列表，请打开该列表，选择“编辑列表”并更改分组。"],
    noGroup: ["No group", "不分组"],
    ungroup: ["Ungroup lists", "解散组"],
    ungroupQuestion: ["Ungroup lists?", "解散这个组？"],
    ungroupHint: ["Only the group will be removed. All lists and tasks will be kept.", "解散组后，组内的列表和任务都会保留。"],
    newTask: ["Add a task", "添加任务"],
    newTaskDueToday: ["Add a task due today", "添加一个今天到期的任务"],
    lostList: ["This list is no longer available. Choose a list for your draft, or restore the list and select it again.", "原列表已不可用。请为草稿选择其他列表，或恢复原列表后重新选中它。"],
    add: ["Add", "添加"],
    task: ["Task details", "任务详情"],
    title: ["Task name", "任务名称"],
    due: ["Due date", "截止日期"],
    dueOn: ["Due {0}", "{0}到期"],
    dueToday: ["Today", "今天"],
    notes: ["Notes", "备注"],
    complete: ["Complete “{0}”", "完成“{0}”"],
    reopen: ["Mark “{0}” as incomplete", "将“{0}”标记为未完成"],
    importantFlag: ["Important flag for “{0}”", "“{0}”的重要标记"],
    markImportant: ["Mark as important", "标记为重要"],
    removeImportant: ["Remove from Important", "删除重要标记"],
    addDayTip: ["Add task to My Day", "向“我的一天”添加任务"],
    removeDayTip: ["Remove task from My Day", "从“我的一天”中删除任务"],
    save: ["Save", "保存"],
    close: ["Close", "关闭"],
    cancel: ["Cancel", "取消"],
    delete: ["Delete", "删除"],
    deleteTask: ["Delete task?", "删除任务？"],
    deleteList: ["Delete list?", "删除列表？"],
    deleteHint: ["You can restore this task from Recently Deleted for 30 days. Unsaved edits will be lost.", "任务将移至“最近删除”，30 天内可以恢复。未保存的编辑会丢失。"],
    deleteListHint: ["Deleting “{0}” will hide its tasks. Restore the list from Recently Deleted within 30 days to get them back.", "删除“{0}”后，列表中的任务会一起隐藏。30 天内从“最近删除”恢复列表即可找回这些任务。"],
    restore: ["Restore", "恢复"],
    restoreNamed: ["Restore “{0}”", "恢复“{0}”"],
    restoreList: ["Restore the list first", "请先恢复所属列表"],
    empty: ["This list is empty", "列表为空"],
    emptyHint: ["Add your first task above.", "在上方输入任务名称即可添加。"],
    emptyToday: ["Focus on your day", "专注于你的一天"],
    emptyTodayHint: ["Get things done with My Day, a list that refreshes every day.", "使用“我的一天”完成任务，这是一个每天都会刷新的列表。"],
    emptyStar: ["Important tasks", "重要任务"],
    emptyStarHint: ["Try starring some tasks to see them here.", "尝试为一些任务加星标，以便在此处查看它们。"],
    emptyPlanned: ["Planned tasks", "计划的任务"],
    emptyPlannedHint: ["Tasks with due dates or reminders show up here.", "此处显示带有截止日期或提醒的任务。"],
    emptyAllHint: ["All your incomplete tasks show up here.", "所有未完成的任务都会显示在此处。"],
    emptyDone: ["Completed tasks", "已完成任务"],
    emptyDoneHint: ["All your completed tasks show up here.", "所有已完成的任务都会显示在此处。"],
    emptyInbox: ["Unsorted tasks", "未排序的任务"],
    emptyInboxHint: ["Tasks show up here if they aren’t part of any lists you’ve created.", "未包含在你所创建的任何列表中的任务会在此处显示。"],
    emptyTrash: ["No recently deleted items", "最近没有删除的内容"],
    emptyTrashHint: ["You can restore items for up to 30 days.", "删除后 30 天内可以恢复。"],
    nothing: ["No search results", "无搜索结果"],
    trySearch: ["Try another task name, note or list.", "试试其他任务名称、备注或列表名称。"],
    insecure: ["Use HTTPS or open this page on localhost to sign in.", "请使用 HTTPS 或通过本机 localhost 访问后登录。"],
    denied: ["Check your username and password and try again.", "请检查用户名和密码后重试。"],
    expired: ["Your session has ended. Please sign in again.", "本次登录已失效，请重新登录。"],
    busy: ["Too many requests. Please wait and try again.", "请求过于频繁，请稍后再试。"],
    failed: ["Couldn’t connect to the server. Check your connection and try again.", "无法连接服务器，请检查网络后重试。"],
    signInError: ["Couldn’t sign in. Try again later.", "无法登录，请稍后重试。"],
    readError: ["Couldn't load tasks. Select Refresh to try again.", "无法读取任务，请点击“刷新”重试。"],
    savedError: ["Saved, but couldn't reload tasks. Select Refresh to see your changes.", "已保存，但未能重新读取任务。请点击“刷新”查看结果。"],
    uncertain: ["Couldn't confirm the change. Refresh before trying again.", "未能确认保存结果，请先点击“刷新”核对后再试。"],
    retryCreate: ["Couldn't confirm the save. Retry with this draft unchanged to avoid a duplicate.", "未能确认保存结果。请保持草稿内容不变并重试，以免重复创建。"],
    logoutError: ["This page cleared your sign-in, but the server didn’t confirm sign-out. End this session on the Sign-in history and security page.", "已清除本页的登录信息，但服务器未确认退出。请前往“登录记录与安全”撤销本次登录。"],
    invalid: ["Check the name, date and length of your notes.", "请检查名称、日期和备注长度。"],
    taskConflict: ["This task or its list has changed. Copy any edits you want to keep, close the editor and select Refresh.", "任务或所属列表已变更。请先复制要保留的修改，关闭编辑框后点击“刷新”。"],
    listConflict: ["This list or its group has changed. Copy any edits you want to keep, close the editor and select Refresh.", "列表或所属组已变更。请先复制要保留的修改，关闭编辑框后点击“刷新”。"],
    groupConflict: ["This group has changed. Copy any edits you want to keep, close the editor and select Refresh.", "此组已变更。请先复制要保留的修改，关闭编辑框后点击“刷新”。"],
    changed: ["This item has changed. Select Refresh to see the latest version.", "此项已变更，请点击“刷新”查看最新内容。"]
};

const emptyStates = {
    today: ["emptyToday", "emptyTodayHint"],
    star: ["emptyStar", "emptyStarHint"],
    planned: ["emptyPlanned", "emptyPlannedHint"],
    all: ["pageTitle", "emptyAllHint"],
    done: ["emptyDone", "emptyDoneHint"],
    inbox: ["emptyInbox", "emptyInboxHint"],
    trash: ["emptyTrash", "emptyTrashHint"],
    search: ["nothing", "trySearch"],
    list: ["empty", "emptyHint"]
};

const $ = id => document.getElementById(id);
const editor = $("editor");
const confirmation = $("confirmation");
const secure = window.isSecureContext && (location.protocol === "https:" ||
    (location.protocol === "http:" && ["127.0.0.1", "[::1]", "localhost"].includes(location.hostname)));
let chinese = /^zh\b/i.test(navigator.language);
const t = key => strings[key][chinese ? 1 : 0];
// A title can contain replacement patterns such as $&. Insert it verbatim.
const format = (key, value) => t(key).replace("{0}", () => value);
let token = "";
let data, pending, expiryTimer, midnightTimer, editing, error;
let view = "all";
let draftNeedsList = false;
let quickDraft = {};
let folded = false;
const collapsedGroups = new Set();

function element(tag, className, text) {
    const el = document.createElement(tag);
    el.className = className;
    if (text != null) el.textContent = text;
    return el;
}

function icon(id) {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    const use = document.createElementNS(svg.namespaceURI, "use");
    use.setAttribute("href", "#i-" + id);
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    svg.append(use);
    return svg;
}

function button(className, label, action, symbol) {
    const el = element("button", className);
    el.onclick = action;
    el.title = label;
    el.setAttribute("aria-label", label);
    if (symbol) el.append(icon(symbol));
    return el;
}

function localDay() {
    const now = new Date();
    return [now.getFullYear(), String(now.getMonth() + 1).padStart(2, "0"), String(now.getDate()).padStart(2, "0")].join("-");
}

function myDay(fields, today) {
    return fields.day === today || (fields.due === today && fields.excluded_day !== today);
}

function updateDayCheckbox() {
    if (editing?.kind !== "task") return;
    if (!editing.dayChanged) {
        $("day").checked = myDay({ ...editing.item.fields, due: $("due").value }, localDay());
    }
    $("day-label").title = t($("day").checked ? "removeDayTip" : "addDayTip");
}

function dateLabel(date, options) {
    return date.toLocaleDateString(document.documentElement.lang, options);
}

function setMenu(open) {
    $("workspace").classList.toggle("open", open);
    $("menu").setAttribute("aria-expanded", open);
    $("board").inert = open;
    if (open) {
        const current = $("sidebar").querySelector("[aria-current]");
        const target = current && !current.closest("[hidden]") ? current : $("sidebar").querySelector("button");
        target?.focus();
    }
}

function selectView(id) {
    draftNeedsList = false;
    view = id;
    folded = false;
    $("search").value = "";
    $("board").scrollTop = 0;
}

function navigate(id) {
    setMenu(false);
    selectView(id);
    renderBoard();
    $("heading").focus({ preventScroll: true });
}

function navItem(id, label, count, selected, custom) {
    const badge = custom?.list_icon;
    const item = button("", label, () => navigate(id));
    item.dataset.view = id;
    if (selected) item.setAttribute("aria-current", "page");
    item.append(badge ? element("b", "", badge.emoji) : icon(custom ? "list" : id));
    item.append(element("span", "", badge ? badge.label : label));
    if (count) item.append(element("small", "", count));
    return item;
}

function renderLists(lists, counts, current) {
    const root = $("lists");
    root.replaceChildren();
    const members = new Map();
    for (const group of data.groups) {
        const { id, fields: { title } } = group;
        const heading = element("div", "group-heading");
        const children = element("div", "group-lists");
        children.id = "lists-" + id;
        children.hidden = collapsedGroups.has(id);
        children.setAttribute("role", "group");
        children.setAttribute("aria-label", title);
        const toggle = button("toggle", title, () => {
            children.hidden = !children.hidden;
            if (children.hidden) collapsedGroups.add(id);
            else collapsedGroups.delete(id);
            toggle.setAttribute("aria-expanded", !children.hidden);
        }, "chevron");
        toggle.id = "group-" + id;
        toggle.setAttribute("aria-expanded", !children.hidden);
        toggle.setAttribute("aria-controls", children.id);
        toggle.append(element("span", "", title));
        heading.append(toggle, button("icon", format("editNamedGroup", title), () => edit("group", group), "pencil"));
        const add = button("add-list", format("newListInGroup", title), () => edit("list", null, id), "plus");
        add.append(t("newList"));
        children.append(add);
        members.set(id, children);
        root.append(heading, children);
    }
    for (const list of lists.values()) {
        const item = navItem(list.id, list.fields.title, counts.get(list.id), list === current, list);
        const group = members.get(list.fields.group);
        if (group) group.insertBefore(item, group.lastChild);
        else root.append(item);
    }
}

function taskRow(item, listName, today, listIcon) {
    const fields = item.fields;
    const row = element("li", fields.done ? "row completed" : "row");
    const check = button("icon check", format(fields.done ? "reopen" : "complete", fields.title),
        () => change("task", item, { done: !fields.done }), "check");
    const body = button("body", fields.title, () => edit("task", item));
    body.append(element("span", "text", fields.title));
    const meta = element("small", "meta");
    const descriptions = [];
    function hint(symbol, label, style = "", description = label) {
        const part = element("span", style);
        if (symbol) part.append(icon(symbol));
        part.append(element("span", "hint-label", label));
        part.title = description;
        descriptions.push(description);
        meta.append(part);
    }
    // The original title already contains the list emoji.
    if (listName) hint(listIcon ? null : "list", listName);
    if (myDay(fields, today) && view !== "today") hint("today", t("today"), "highlight");
    if (fields.due) {
        // Due dates are calendar days, even in zones that skipped a whole day.
        const date = new Date(fields.due + "T00:00:00Z");
        const label = fields.due === today ? t("dueToday") : dateLabel(date, {
            timeZone: "UTC",
            month: "short", day: "numeric", year: fields.due.slice(0, 4) === today.slice(0, 4) ? undefined : "numeric"
        });
        hint("planned", label, !fields.done && fields.due < today ? "overdue" : "", format("dueOn", label));
    }
    if (fields.notes) hint("all", t("notes"));
    if (descriptions.length) {
        meta.setAttribute("aria-hidden", "true");
        body.append(meta);
        body.setAttribute("aria-description", descriptions.join(chinese ? "，" : ", "));
    }
    const star = button("icon star", format("importantFlag", fields.title),
        () => change("task", item, { star: !fields.star }), "star");
    // Keep the toggle's accessible name stable. The tooltip describes the next action.
    star.title = t(fields.star ? "removeImportant" : "markImportant");
    star.setAttribute("aria-pressed", !!fields.star);
    row.append(check, body, star);
    return row;
}

function deletedRow(kind, item, blocked) {
    const row = element("li", "row");
    const body = element("span", "body", item.fields.title);
    if (blocked) body.append(element("small", "meta", t("restoreList")));
    const restore = button("restore", format("restoreNamed", item.fields.title),
        () => change(kind, item, { deleted: false }));
    restore.disabled = blocked;
    restore.textContent = t("restore");
    row.append(icon(kind === "list" ? "list" : "all"), body, restore);
    return row;
}

function renderBoard() {
    $("quick").hidden = !data;
    $("new-list").disabled = $("new-group").disabled = !data;
    if (!data) {
        $("heading").textContent = t("all");
        return;
    }
    const today = localDay();
    const query = $("search").value.trim().toLocaleLowerCase();
    const lists = new Map(data.lists.filter(l => !l.deleted_at).map(l => [l.id, l]));
    const listOf = item => item.fields.list ?? "inbox";
    const available = item => listOf(item) === "inbox" || lists.has(listOf(item));
    const listName = item => lists.get(listOf(item))?.fields.title ?? t("inbox");
    const active = data.tasks.filter(item => !item.deleted_at);
    const removedLists = data.lists.filter(item => item.deleted_at);
    const removedTasks = data.tasks.filter(item => item.deleted_at);
    const views = {
        today: f => myDay(f, today),
        star: f => f.star,
        planned: f => f.due || f.remind,
        all: () => true,
        done: f => f.done,
        inbox: f => !f.list || f.list === "inbox",
        trash: () => false
    };
    if (!Object.hasOwn(views, view) && !lists.has(view)) {
        // A refresh can remove the selected list while the user is typing.
        // Falling back to All must not silently submit the draft to the inbox.
        draftNeedsList = !!$("quick-title").value.trim();
        view = "all";
    }
    const current = lists.get(view);
    const trash = !query && view === "trash";
    const counts = new Map();
    for (const item of active) {
        const id = listOf(item);
        if (!item.fields.done) counts.set(id, (counts.get(id) ?? 0) + 1);
    }
    $("views").replaceChildren(...Object.entries(views).map(([id, matches]) => {
        const count = id === "trash" ? removedLists.length + removedTasks.length :
            active.filter(({ fields }) => (id === "done" || !fields.done) && matches(fields)).length;
        return navItem(id, t(id), count, !query && view === id);
    }));
    renderLists(lists, counts, query ? null : current);
    $("heading").textContent = query ? t("results") : current?.fields.title ?? t(view);
    const hasDeletedItems = removedLists.length || removedTasks.length;
    $("summary").textContent = trash ? (hasDeletedItems ? t("retention") : "") :
        dateLabel(new Date(), { weekday: "long", month: "long", day: "numeric" });
    $("edit-list").hidden = !!query || !current;
    $("edit-list").onclick = current ? () => edit("list", current) : null;
    $("quick").hidden = !!query || trash || view === "done";
    renderDraft();
    $("quick-title").placeholder = t(view === "planned" ? "newTaskDueToday" : "newTask");
    $("quick-title").setAttribute("aria-label", $("quick-title").placeholder);
    const rows = $("rows");
    rows.replaceChildren();
    if (trash) {
        const group = element("ul");
        for (const list of removedLists) group.append(deletedRow("list", list, false));
        for (const item of removedTasks) group.append(deletedRow("task", item, !available(item)));
        if (group.childElementCount) rows.append(group);
    } else {
        const open = element("ul");
        const done = element("ul");
        for (const item of active) {
            const f = item.fields;
            const match = query ? [f.title, f.notes, listName(item)].some(s => s?.toLocaleLowerCase().includes(query)) :
                current ? listOf(item) === view : views[view](f);
            if (!match) continue;
            const name = query || view !== listOf(item) ? listName(item) : "";
            (f.done ? done : open).append(taskRow(item, name, today, lists.get(listOf(item))?.list_icon));
        }
        if (open.childElementCount) rows.append(open);
        if (done.childElementCount) {
            if (query || view !== "done") {
                const label = format("completedCount", done.childElementCount);
                const fold = button("", label, () => {
                    folded = !folded;
                    done.hidden = folded;
                    fold.setAttribute("aria-expanded", !folded);
                }, "chevron");
                fold.id = "fold";
                fold.append(label);
                fold.setAttribute("aria-expanded", !folded);
                done.hidden = folded;
                rows.append(fold);
            }
            rows.append(done);
        }
    }
    $("empty").hidden = !!rows.childElementCount;
    const [title, hint] = emptyStates[query ? "search" : current ? "list" : view];
    $("empty-title").textContent = t(title);
    $("hint").textContent = t(hint);
}

function render() {
    document.documentElement.lang = chinese ? "zh-Hans" : "en";
    document.title = "Dayplify · " + t(token ? "pageTitle" : "signIn");
    document.querySelectorAll("[data-text]").forEach(el => el.textContent = t(el.dataset.text));
    document.querySelectorAll("[data-label]").forEach(el => {
        el.title = t(el.dataset.tip ?? el.dataset.label);
        el.setAttribute("aria-label", t(el.dataset.label));
    });
    document.querySelectorAll("[data-placeholder]").forEach(el => {
        el.placeholder = t(el.dataset.placeholder);
        el.setAttribute("aria-label", el.placeholder);
    });
    $("language").lang = chinese ? "en" : "zh-Hans";
    $("login").hidden = !!token;
    for (const id of ["workspace", "refresh", "logout", "search-bar", "menu"]) $(id).hidden = !token;
    for (const field of $("credentials").elements) field.disabled = !secure || !!pending;
    $("login-error").textContent = !secure ? t("insecure") : !token && error ? t(error) : "";
    $("error").textContent = token && error ? t(error) : "";
    if (token) renderBoard();
}

function closeEditor() {
    confirmation.close();
    editor.close();
    editing = undefined;
    $("details").reset();
    $("list").replaceChildren();
    $("group").replaceChildren();
    $("day").onchange = $("due").onchange = null;
    $("form-error").textContent = "";
}

function clearSession(reason) {
    clearTimeout(expiryTimer);
    clearTimeout(midnightTimer);
    pending?.abort();
    token = "";
    data = pending = undefined;
    view = "all";
    draftNeedsList = false;
    renderDraft();
    folded = false;
    collapsedGroups.clear();
    error = reason;
    setMenu(false);
    closeEditor();
    $("credentials").reset();
    $("quick").reset();
    $("search").value = "";
    $("edit-list").onclick = null;
    for (const id of ["name", "avatar", "heading", "views", "lists", "rows", "summary"]) $(id).replaceChildren();
    $("empty").hidden = true;
    $("edit-list").hidden = true;
    setBusy(false);
    render();
    $("username").focus();
}

function setBusy(busy) {
    document.body.setAttribute("aria-busy", busy);
    $("workspace").inert = $("details").inert = busy;
    for (const id of ["menu", "refresh", "logout", "language", "search"]) $(id).disabled = busy;
    for (const field of $("credentials").elements) field.disabled = !secure || busy;
    $("submit").querySelector("span").textContent = t(busy ? "signingIn" : "enter");
}

async function api(path, body, signal, keepalive = false) {
    const headers = {};
    if (token) headers.Authorization = "Bearer " + token;
    if (body) headers["Content-Type"] = "application/json";
    const response = await fetch("../v1/" + path, {
        method: body || path === "logout" ? "POST" : "GET",
        headers, body: JSON.stringify(body), signal, keepalive,
        cache: "no-store", credentials: "omit", redirect: "error"
    });
    if (!response.ok) throw response.status;
    if (response.status !== 204) return response.json();
}

// Serialize edits and refreshes so an earlier read cannot replace a later
// result. Only dismiss the current draft once the server confirms its write.
async function request(path, body, saved) {
    if (!secure || pending) return;
    const controller = pending = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 25000);
    error = undefined;
    $("form-error").textContent = $("error").textContent = $("login-error").textContent = "";
    setBusy(true);
    let reading = !body;
    let savedGroup, createdList;
    try {
        if (path === "logout") {
            await api(path, undefined, controller.signal);
            if (pending === controller) clearSession();
            return;
        }
        if (body) {
            const result = await api(path, body, controller.signal);
            if (pending !== controller) return;
            if (path === "tasks/login") {
                token = result.token;
                $("name").textContent = result.username;
                $("avatar").textContent = result.username[0].toUpperCase();
                $("credentials").reset();
                expiryTimer = setTimeout(() => clearSession("expired"), 30 * 60 * 1000);
                // A session can span one local midnight. Keep drafts and retry IDs intact.
                const now = new Date();
                const midnight = new Date(now);
                midnight.setHours(24, 0, 0, 0);
                midnightTimer = setTimeout(() => {
                    renderBoard();
                    updateDayCheckbox();
                }, midnight - now);
            } else {
                if (body.kind === "group" && !body.changes.deleted) savedGroup = result.id;
                if (body.kind === "list" && !body.id) createdList = result.id;
                saved?.(result);
                closeEditor();
            }
            reading = true;
        }
        const snapshot = await api("tasks", undefined, controller.signal);
        if (pending !== controller) return;
        snapshot.groups.sort((a, b) => a.created - b.created);
        snapshot.lists.sort((a, b) => a.created - b.created);
        snapshot.tasks.sort((a, b) => b.created - a.created);
        data = snapshot;
        // Until the reload succeeds the old snapshot would treat the new list
        // as deleted and block an unrelated quick-entry draft.
        if (createdList) selectView(createdList);
    } catch (status) {
        if (pending !== controller) return;
        if (path === "logout") return clearSession(status === 401 ? undefined : "logoutError");
        if (token && status === 401) return clearSession("expired");
        if (!token) error = [400, 401, 422].includes(status) ? "denied" : status === 429 ? "busy" :
            typeof status === "number" ? "signInError" : "failed";
        else if (reading) {
            error = path === "tasks" && body ? "savedError" : status === 429 ? "busy" : "readError";
        } else {
            const message = status === 409 ? (editor.open ? body.kind + "Conflict" : "changed") :
                [400, 413, 422].includes(status) ? "invalid" : status === 429 ? "busy" :
                body.request_id ? "retryCreate" : "uncertain";
            if (editor.open) $("form-error").textContent = t(message);
            else error = message;
        }
    } finally {
        clearTimeout(timeout);
        if (pending === controller) {
            pending = undefined;
            setBusy(false);
            render();
            if (error) {
                setMenu(false);
                $("board").scrollTop = 0;
            }
            if (!token) $("password").focus();
            else if (editor.open) $("title").focus();
            else if (savedGroup) $("group-" + savedGroup)?.focus();
            else if (body && !body.id && body.kind === "task") $("quick-title").focus();
        }
    }
}

function change(kind, item, changes, saved) {
    const body = { kind, id: item?.id, expected: item?.heads, changes };
    if (!item) {
        // Quick entry and the modal editor can have separate unsaved drafts.
        // Keep a key only for a retry of this exact creation, including its list.
        const draft = kind === "task" ? quickDraft : editing;
        const payload = JSON.stringify(changes);
        if (draft.creation?.payload !== payload) {
            draft.creation = { payload, id: crypto.randomUUID() };
        }
        body.request_id = draft.creation.id;
    }
    return request("tasks", body, saved);
}

function edit(kind, item, defaultGroup) {
    const task = kind === "task";
    const group = kind === "group";
    if (!group) setMenu(false);
    const fields = item?.fields ?? {};
    editing = { kind, item };
    const action = t(group ? "ungroup" : "delete");
    const heading = group ? (item ? "editGroup" : "newGroup") : (item ? "editList" : "newList");
    $("editor-title").textContent = t(task ? "task" : heading);
    $("title-label").textContent = t(task ? "title" : group ? "groupTitle" : "listTitle");
    $("title").value = fields.title ?? "";
    editing.originalTitle = $("title").value;
    $("delete").hidden = !item;
    $("delete").classList.toggle("ungroup", group);
    $("delete").title = $("delete").querySelector("span").textContent = action;
    $("delete").setAttribute("aria-label", action);
    $("confirm").textContent = action;
    $("task-fields").hidden = !task;
    $("group-hint").hidden = !group;
    $("list-group").hidden = kind !== "list" || !data.groups.length;
    if (kind === "list") {
        $("group").replaceChildren(new Option(t("noGroup"), ""), ...data.groups.map(g => new Option(g.fields.title, g.id)));
        editing.originalGroup = data.groups.some(g => g.id === fields.group) ? fields.group : "";
        $("group").value = defaultGroup ?? editing.originalGroup;
    }
    if (task) {
        const lists = data.lists.filter(l => !l.deleted_at);
        $("list").replaceChildren(new Option(t("inbox"), "inbox"), ...lists.map(l => new Option(l.fields.title, l.id)));
        $("list").value = fields.list ?? "inbox";
        $("due").value = fields.due ?? "";
        $("notes").value = fields.notes ?? "";
        // Due today is automatic unless explicitly excluded by the user.
        updateDayCheckbox();
        $("day").onchange = () => {
            editing.dayChanged = true;
            updateDayCheckbox();
        };
        $("due").onchange = updateDayCheckbox;
    }
    // Assigning a value puts the caret at the end, hiding the start of long titles.
    $("title").setSelectionRange(0, 0);
    editor.showModal();
    $("title").focus();
    $("title").scrollLeft = 0;
}

$("details").onsubmit = event => {
    event.preventDefault();
    const { kind, item, dayChanged } = editing;
    const title = $("title").value.trim();
    if (!title) return $("title").focus();
    const fields = item?.fields ?? {};
    const changes = {};
    if ($("title").value !== editing.originalTitle) changes.title = title;
    if (kind === "list" && $("group").value !== editing.originalGroup) changes.group = $("group").value || null;
    if (kind === "task") {
        const due = $("due").value || null;
        if (due !== (fields.due ?? null)) changes.due = due;
        if ($("list").value !== (fields.list ?? "inbox")) changes.list = $("list").value;
        if ($("notes").value !== (fields.notes ?? "").replace(/\r\n?/g, "\n")) changes.notes = $("notes").value;
        // Midnight or a new due date can make an explicit choice look automatic.
        // Keep it independent of later rescheduling, as in the native editors.
        if (dayChanged) {
            const today = localDay();
            changes.day = $("day").checked ? today : null;
            changes.excluded_day = $("day").checked ? null : today;
        }
    }
    if (!Object.keys(changes).length) return closeEditor();
    change(kind, item, changes, () => {
        if (changes.group) collapsedGroups.delete(changes.group);
    });
};

function renderDraft() {
    $("quick").querySelector("button").disabled = draftNeedsList;
    $("draft-warning").textContent = draftNeedsList && !$("quick").hidden ? t("lostList") : "";
}

$("quick").onreset = () => { quickDraft = {}; };
$("quick-title").oninput = () => {
    if (!$("quick-title").value.trim()) {
        quickDraft = {};
        draftNeedsList = false;
        renderDraft();
    }
};
$("quick").onsubmit = event => {
    event.preventDefault();
    if (draftNeedsList || pending || !data) return;
    const title = $("quick-title").value.trim();
    if (!title) return $("quick-title").focus();
    const changes = { title, list: data.lists.some(list => list.id === view) ? view : "inbox" };
    // A retry after midnight must send the original date to reuse the creation ID.
    if (quickDraft.title !== title || quickDraft.view !== view) {
        Object.assign(quickDraft, { title, view, date: localDay() });
    }
    if (view === "today") changes.day = quickDraft.date;
    if (view === "star") changes.star = true;
    if (view === "planned") changes.due = quickDraft.date;
    change("task", null, changes, () => $("quick").reset());
};

$("credentials").onsubmit = event => {
    event.preventDefault();
    const username = $("username").value.trim();
    const password = $("password").value;
    $("password").value = "";
    request("tasks/login", { username, password });
};

$("new-list").onclick = () => edit("list");
$("new-group").onclick = () => edit("group");
$("close").onclick = $("cancel").onclick = closeEditor;
editor.oncancel = event => {
    event.preventDefault();
    if (!pending) closeEditor();
};
$("delete").onclick = () => {
    const list = editing.kind === "list";
    const group = editing.kind === "group";
    $("question").textContent = t(group ? "ungroupQuestion" : list ? "deleteList" : "deleteTask");
    $("consequence").textContent = list
        ? format("deleteListHint", editing.originalTitle)
        : t(group ? "ungroupHint" : "deleteHint");
    confirmation.showModal();
};
$("confirm").onclick = () => {
    confirmation.close();
    change(editing.kind, editing.item, { deleted: true });
};
$("back").onclick = () => confirmation.close();
$("search").oninput = () => {
    setMenu(false);
    folded = false;
    $("board").scrollTop = 0;
    renderBoard();
};
$("menu").onclick = () => setMenu(!$("workspace").classList.contains("open"));
$("shade").onclick = () => setMenu(false);
matchMedia("(max-width: 760px)").addEventListener("change", () => setMenu(false));
document.addEventListener("keydown", event => {
    if (event.key === "Escape" && !editor.open && $("workspace").classList.contains("open")) {
        setMenu(false);
        $("menu").focus();
    }
});
$("language").onclick = () => { chinese = !chinese; render(); };
$("logout").onclick = () => request("logout");
$("refresh").onclick = () => request("tasks");
window.addEventListener("pagehide", () => {
    if (token) api("logout", undefined, undefined, true).catch(() => {});
    clearSession();
});
render();
