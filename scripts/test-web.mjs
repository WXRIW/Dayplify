// Exercise the web pages without a browser, network or test account.
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { readFileSync } from "node:fs";
import test from "node:test";
import { createContext, runInContext } from "node:vm";

function webPage(file, environment = {}) {
    const script = readFileSync(new URL("../crates/server/web/" + file, import.meta.url), "utf8");
    const fields = new Map();
    function field(id) {
        if (!fields.has(id)) fields.set(id, {
            elements: [], value: "", querySelector: () => ({}), classList: { toggle() {} },
            setAttribute() {}, replaceChildren() {}, reset() {}, focus() {},
            setSelectionRange(start, end) { this.selectionStart = start; this.selectionEnd = end; },
            showModal() { this.open = true; },
            close() {
                if (!this.open) return;
                this.open = false;
                this.onclose?.();
            }
        });
        return fields.get(id);
    }
    const page = createContext({
        crypto: { randomUUID },
        navigator: { language: "en" },
        window: { addEventListener() {}, isSecureContext: true },
        location: { protocol: "https:" },
        Option: class {},
        matchMedia: () => ({ addEventListener() {} }),
        document: {
            body: field("body"), documentElement: {}, addEventListener() {},
            getElementById: field, querySelectorAll: () => []
        },
        ...environment
    });
    runInContext(script, page);
    return { page, field };
}

function emptyTaskPage() {
    const { page, field } = webPage("tasks/web.js");
    const labels = new Map();
    page.navItem = (id, label) => labels.set(id, label);
    page.element = () => ({});
    page.renderLists = () => {};
    runInContext('token = "mock"; data = { lists: [], groups: [], tasks: [] }; render()', page);
    return { page, field, labels };
}

test("switching languages keeps the task page title distinct from the All view", () => {
    const { page, field, labels } = emptyTaskPage();
    for (const [all, title] of [["All", "All tasks"], ["全部", "所有任务"]]) {
        assert.equal(labels.get("all"), all);
        assert.equal(field("heading").textContent, all);
        assert.equal(field("empty-title").textContent, title);
        assert.equal(page.document.title, "Dayplify · " + title);
        field("language").onclick();
    }
});

test("the group button keeps its short name and a separate tooltip in both languages", () => {
    const { page, field } = emptyTaskPage();
    const button = { dataset: { label: "newGroup", tip: "newGroupTip" }, setAttribute(key, value) { this[key] = value; } };
    page.document.querySelectorAll = selector => selector === "[data-label]" ? [button] : [];
    for (const [label, tip] of [["新建组", "创建新组"], ["New group", "Create a new group"]]) {
        field("language").onclick();
        assert.equal(button["aria-label"], label);
        assert.equal(button.title, tip);
    }
});

test("the mobile drawer focuses the current list unless its group is collapsed", () => {
    const { page, field } = webPage("tasks/web.js");
    let focused, collapsed = false;
    const current = { focus() { focused = "current"; }, closest: () => collapsed };
    const first = { focus() { focused = "first"; } };
    field("sidebar").querySelector = selector => selector === "[aria-current]" ? current : first;
    page.setMenu(true);
    assert.equal(focused, "current");
    page.setMenu(false);
    collapsed = true;
    page.setMenu(true);
    assert.equal(focused, "first");
});

test("empty states follow the selected view, search and language", () => {
    const { page, field } = emptyTaskPage();
    for (const [view, title, hint] of [
        ["today", "Focus on your day", /refreshes every day/],
        ["star", "Important tasks", /starring/],
        ["planned", "Planned tasks", /due dates or reminders/],
        ["all", "All tasks", /incomplete tasks/],
        ["done", "Completed tasks", /completed tasks/],
        ["inbox", "Unsorted tasks", /lists you’ve created/],
        ["trash", "No recently deleted items", /30 days/]
    ]) {
        page.navigate(view);
        assert.equal(field("empty-title").textContent, title);
        assert.match(field("hint").textContent, hint);
        if (view === "trash") assert.equal(field("summary").textContent, "");
    }
    field("search").value = "missing";
    field("search").oninput();
    assert.equal(field("empty-title").textContent, "No search results");
    field("language").onclick();
    assert.equal(field("empty-title").textContent, "无搜索结果");
    assert.match(field("hint").textContent, /列表名称/);
    page.navigate("planned");
    assert.equal(field("quick-title").placeholder, "添加一个今天到期的任务");
    runInContext('data.lists.push({id: "work", fields: {title: "Work"}})', page);
    page.navigate("work");
    assert.equal(field("quick-title").placeholder, "添加任务");
    assert.equal(field("empty-title").textContent, "列表为空");
    assert.match(field("hint").textContent, /上方/);
});

test("due dates keep their calendar day even when the local time zone skipped it", () => {
    const previous = process.env.TZ;
    try {
        process.env.TZ = "Pacific/Apia";
        const { page } = emptyTaskPage();
        page.icon = () => ({});
        let due;
        page.element = (_, style) => {
            const node = { append() {}, setAttribute() {} };
            if (style === "overdue") due = node;
            return node;
        };
        page.taskRow({ fields: { title: "Trip", due: "2011-12-30" } }, "", "2012-01-01");
        assert.match(due.title, /\b30\b/);
    } finally {
        if (previous === undefined) delete process.env.TZ;
        else process.env.TZ = previous;
    }
});

test("the star tooltip names the next action while the toggle keeps its name", () => {
    const { page, field } = emptyTaskPage();
    page.icon = () => ({});
    page.element = () => ({
        append(...items) { this.children = items; },
        setAttribute(key, value) { this[key] = value; }
    });
    for (const [name, add, remove] of [
        ["Important flag for “Work”", "Mark as important", "Remove from Important"],
        ["“Work”的重要标记", "标记为重要", "删除重要标记"]
    ]) {
        for (const star of [false, true]) {
            const row = page.taskRow({ fields: { title: "Work", star } }, "", "2026-12-31");
            const button = row.children.at(-1);
            assert.equal(button.title, star ? remove : add);
            assert.equal(button["aria-label"], name);
            assert.equal(button["aria-pressed"], star);
        }
        field("language").onclick();
    }
});

test("task attributes wrap separately and named actions preserve the user's text", () => {
    const { page, field } = emptyTaskPage();
    page.icon = symbol => ({ symbol });
    page.element = (tag, className, textContent) => ({
        tag, className, textContent, children: [],
        append(...items) { this.children.push(...items); },
        get childElementCount() { return this.children.length; },
        setAttribute(key, value) { this[key] = value; }
    });
    const title = "A·B $&";
    let fold;
    field("rows").append = el => { if (el.id === "fold") fold = el; };
    for (const [complete, reopen, count, description, today] of [
        ["Complete “A·B $&”", "Mark “A·B $&” as incomplete", "Completed (1)", "Work, My Day, Due Today, Notes", "Today"],
        ["完成“A·B $&”", "将“A·B $&”标记为未完成", "已完成（1）", "Work，我的一天，今天到期，备注", "今天"]
    ]) {
        const due = "2026-12-31";
        const [check, body] = page.taskRow({ fields: { title, due, notes: "Private" } }, "Work", due).children;
        assert.equal(check["aria-label"], complete);
        assert.equal(body["aria-label"], title);
        assert.equal(body["aria-description"], description);
        const [, meta] = body.children;
        assert.equal(meta["aria-hidden"], "true");
        assert.deepEqual(meta.children.map(hint => hint.children[0].symbol), ["list", "today", "planned", "all"]);
        assert.ok(meta.children.every(hint => hint.tag === "span" && hint.children[1].className === "hint-label"));
        assert.equal(meta.children[2].children[1].textContent, today);
        const [undo, plain] = page.taskRow({ fields: { title, done: true } }, "", due).children;
        assert.equal(undo["aria-label"], reopen);
        assert.equal(plain.children.length, 1);
        assert.equal(plain["aria-description"], undefined);
        const name = "📋 A・B · " + "Work".repeat(30);
        const single = page.taskRow({ fields: { title } }, name, due, true).children[1];
        assert.equal(single["aria-description"], name);
        const only = single.children[1].children;
        assert.equal(only.length, 1);
        assert.equal(only[0].children.length, 1);
        assert.equal(only[0].children[0].textContent, name);
        runInContext('data.tasks = [{ fields: { title: "Test", done: true } }]; renderBoard()', page);
        assert.equal(fold["aria-label"], count);
        assert.equal(fold.children.at(-1), count);
        fold.onclick();
        assert.equal(fold["aria-expanded"], false);
        fold.onclick();
        assert.equal(fold["aria-expanded"], true);
        field("language").onclick();
    }
});

test("deleted tasks explain a missing list separately from the restore button", () => {
    const { page, field } = emptyTaskPage();
    page.icon = () => ({});
    page.element = (tag, className, textContent) => ({
        textContent, children: [],
        append(...items) { this.children.push(...items); },
        setAttribute(key, value) { this[key] = value; }
    });
    for (const [action, reason] of [["Restore", "Restore the list first"], ["恢复", "请先恢复所属列表"]]) {
        for (const blocked of [true, false]) {
            const [, title, restore] = page.deletedRow("task", { fields: { title: "Plan" } }, blocked).children;
            assert.equal(title.textContent, "Plan");
            assert.equal(title.children[0]?.textContent, blocked ? reason : undefined);
            assert.equal(restore.textContent, action);
            assert.equal(restore["aria-label"], action === "Restore" ? "Restore “Plan”" : "恢复“Plan”");
            assert.equal(restore.disabled, blocked);
        }
        field("language").onclick();
    }
});

test("the editor opens at the beginning of the full title without selecting it", () => {
    const { page, field } = emptyTaskPage();
    const title = "Project review 预算 ".repeat(50);
    for (const kind of ["task", "list", "group"]) {
        field("title").scrollLeft = 100;
        page.edit(kind, { fields: { title } });
        const input = field("title");
        assert.equal(input.value, title);
        assert.equal(input.scrollLeft, 0);
        assert.equal(input.selectionStart, 0);
        assert.equal(input.selectionEnd, 0);
        page.closeEditor();
    }
});

test("delete confirmation names the saved list even with an unsaved rename", () => {
    for (const language of ["en", "zh"]) {
        const { page, field } = webPage("tasks/web.js", { navigator: { language } });
        runInContext("data = { groups: [] }", page);
        page.edit("list", { fields: { title: "Work $&" } });
        field("title").value = "Draft";
        field("delete").onclick();
        assert.equal(field("question").textContent, language === "en" ? "Delete list?" : "删除列表？");
        assert.ok(field("consequence").textContent.includes("“Work $&”"));
    }
});

test("deleting a task warns about unsaved edits and only submits the deletion", () => {
    for (const [language, title, warning] of [
        ["en", "Delete task?", /Recently Deleted.*30 days.*Unsaved edits will be lost/],
        ["zh", "删除任务？", /“最近删除”.*30 天.*未保存的编辑会丢失/]
    ]) {
        const { page, field } = webPage("tasks/web.js", { navigator: { language } });
        runInContext("data = { lists: [] }", page);
        page.edit("task", { fields: { title: "Saved" } });
        field("title").value = "Draft";
        field("notes").value = "Unsaved";
        field("delete").onclick();
        assert.equal(field("question").textContent, title);
        assert.match(field("consequence").textContent, warning);
        let submitted;
        page.change = (_, item, changes) => { submitted = { ...changes }; };
        field("confirm").onclick();
        assert.deepEqual(submitted, { deleted: true });
    }
});

test("a conflict identifies the edited object and keeps the draft open", async () => {
    for (const [kind, en, zh] of [
        ["task", "task or its list", "任务或所属列表"],
        ["list", "list or its group", "列表或所属组"],
        ["group", "group", "此组"]
    ]) {
        for (const text of [en, zh]) {
            const { page, field } = timedPage("tasks/web.js");
            if (text === zh) field("language").onclick();
            runInContext('token = "mock"; data = { lists: [], groups: [] }', page);
            page.api = async () => { throw 409; };
            page.renderBoard = () => {};
            const item = { id: "work", fields: { title: "Work" } };
            page.edit(kind, item);
            field("title").value = "Draft";
            await page.change(kind, item, { title: "Draft" });
            assert.ok(field("editor").open);
            assert.equal(field("title").value, "Draft");
            assert.ok(field("form-error").textContent.includes(text));
            assert.match(field("form-error").textContent, /close the editor.*Refresh|关闭编辑框.*刷新/);
        }
    }
});

test("My Day hints track manual changes in both languages", () => {
    for (const [language, add, remove] of [
        ["en", "Add task to My Day", "Remove task from My Day"],
        ["zh", "向“我的一天”添加任务", "从“我的一天”中删除任务"]
    ]) {
        const { page, field } = webPage("tasks/web.js", { navigator: { language } });
        runInContext("data = { lists: [] }", page);
        page.edit("task", { fields: { title: "Work" } });
        assert.equal(field("day-label").title, add);
        field("day").checked = true;
        field("day").onchange();
        assert.equal(field("day-label").title, remove);
    }
});

function quickEntry() {
    const { page, field } = webPage("tasks/web.js");
    runInContext('data = { lists: [{ id: "work" }, { id: "home" }] }', page);
    const form = field("quick");
    form.reset = () => form.onreset();
    let submission;
    page.request = (path, body, saved) => {
        assert.equal(path, "tasks");
        submission = { body, saved };
    };
    return (view, date, title = "Buy milk") => {
        page.selectedView = view;
        runInContext("view = selectedView", page);
        page.localDay = () => date;
        field("quick-title").value = title;
        field("quick-title").oninput();
        submission = undefined;
        if (title) form.onsubmit({ preventDefault() {} });
        return submission;
    };
}

for (const [view, dateField] of [["today", "day"], ["planned", "due"]]) {
    test(view + " retries keep the original date and creation ID across midnight", () => {
        const submit = quickEntry();
        const first = submit(view, "2026-12-31");
        assert.ok(first.body.request_id);
        assert.equal(first.body.changes[dateField], "2026-12-31");
        const retry = submit(view, "2027-01-01");
        assert.deepEqual(retry.body, first.body);
        retry.saved();
        const next = submit(view, "2027-01-01");
        assert.notEqual(next.body.request_id, first.body.request_id);
        assert.equal(next.body.changes[dateField], "2027-01-01");
    });
}

test("editing, clearing or redirecting a draft starts a new creation", () => {
    const submit = quickEntry();
    const first = submit("today", "2026-12-31").body;
    const edited = submit("today", "2027-01-01", "Buy bread").body;
    assert.notEqual(first.request_id, edited.request_id);
    assert.equal(edited.changes.day, "2027-01-01");
    const work = submit("work", "2027-01-01").body;
    const home = submit("home", "2027-01-01").body;
    assert.equal(home.changes.list, "home");
    assert.notEqual(work.request_id, home.request_id);
    submit("home", "2027-01-01", "");
    assert.notEqual(home.request_id, submit("home", "2027-01-01").body.request_id);
});

function timedPage(file) {
    let now = new Date(2026, 11, 31, 23, 59).getTime();
    const timers = new Map();
    const { page, field } = webPage(file, {
        AbortController,
        Date: class extends Date {
            constructor(...args) { super(...(args.length ? args : [now])); }
            static now() { return now; }
        },
        setTimeout(callback, delay) { timers.set(callback, now + delay); return callback; },
        clearTimeout(callback) { timers.delete(callback); }
    });
    function advance(ms) {
        now += ms;
        for (const [callback, deadline] of [...timers]) {
            if (deadline <= now && timers.delete(callback)) callback();
        }
    }
    return { page, field, advance };
}

async function beforeMidnight() {
    const { page, field, advance } = timedPage("tasks/web.js");
    const task = { fields: { title: "Buy milk", due: "2027-01-01" } };
    page.api = async path => path === "tasks/login" ? { username: "Demo", token: "mock" } :
        { groups: [], lists: [], tasks: [task] };
    const board = {};
    page.renderBoard = () => { board.inMyDay = page.myDay(task.fields, page.localDay()); };
    await page.request("tasks/login", {});
    page.edit("task", task);
    return { page, field, board, midnight: () => advance(60000) };
}

test("midnight refreshes My Day and automatic checks without replacing edits", async () => {
    const { field, board, midnight } = await beforeMidnight();
    field("title").value = "Buy bread";
    assert.equal(board.inMyDay, false);
    assert.equal(field("day").checked, false);
    assert.equal(field("day-label").title, "Add task to My Day");
    midnight();
    assert.equal(board.inMyDay, true);
    assert.equal(field("day").checked, true);
    assert.equal(field("day-label").title, "Remove task from My Day");
    assert.equal(field("title").value, "Buy bread");
});

test("midnight respects an explicit My Day choice and the draft due date", async () => {
    const { field, midnight } = await beforeMidnight();
    field("due").value = "2027-01-02";
    field("due").onchange();
    field("day").checked = true;
    field("day").onchange();
    midnight();
    assert.equal(field("day").checked, true);
    assert.equal(field("due").value, "2027-01-02");
});

test("an explicit My Day choice survives midnight and a later due-date change", async () => {
    const { page, field, midnight } = await beforeMidnight();
    field("day").checked = true;
    field("day").onchange();
    midnight();
    // The due date now also puts the task in My Day. The manual choice
    // should still hold if a second device reschedules it.
    let changes;
    page.change = (_, item, patch) => { changes = patch; };
    field("details").onsubmit({ preventDefault() {} });
    assert.equal(changes?.day, "2027-01-01");
    assert.equal(changes.excluded_day, null);
    assert.equal(page.myDay({ ...changes, due: "2027-01-02" }, page.localDay()), true);
});

test("an automatic My Day check after midnight does not pin the task", async () => {
    const { page, field, midnight } = await beforeMidnight();
    midnight();
    field("title").value = "New title";
    let changes;
    page.change = (_, item, patch) => { changes = patch; };
    field("details").onsubmit({ preventDefault() {} });
    assert.deepEqual(Object.keys(changes), ["title"]);
});

test("moving a due date before saving cannot discard an explicit My Day exclusion", async () => {
    const { page, field, midnight } = await beforeMidnight();
    midnight();
    field("day").checked = false;
    field("day").onchange();
    field("due").value = "2027-01-02";
    field("due").onchange();
    let changes;
    page.change = (_, item, patch) => { changes = patch; };
    field("details").onsubmit({ preventDefault() {} });
    assert.equal(changes.due, "2027-01-02");
    assert.equal(changes.excluded_day, "2027-01-01");
    assert.equal(page.myDay({ ...changes, due: "2027-01-01" }, page.localDay()), false);
});

test("signing out cancels the pending midnight refresh", async () => {
    const { page, midnight } = await beforeMidnight();
    page.clearSession();
    page.renderBoard = () => assert.fail("unexpected refresh after sign-out");
    midnight();
});

for (const failed of [true, false]) {
    test("new list preserves a quick draft when the reload " + (failed ? "fails" : "spans midnight"), async () => {
        const { page, field, advance } = timedPage("tasks/web.js");
        page.navItem = page.renderLists = () => {};
        page.element = () => ({});
        const work = { id: "work", fields: { title: "Work" } };
        const home = { id: "home", fields: { title: "Home" } };
        let saved = false;
        page.api = async (path, body) => {
            if (path === "tasks/login") return { username: "Demo", token: "mock" };
            if (body) {
                saved = true;
                return { id: home.id };
            }
            if (!saved) return { lists: [work], groups: [], tasks: [] };
            if (failed) throw 503;
            advance(10000);
            return { lists: [work, home], groups: [], tasks: [] };
        };
        await page.request("tasks/login", {});
        advance(50000);
        page.navigate(work.id);
        field("quick-title").value = "Buy milk";
        field("new-list").onclick();
        field("title").value = "Home";
        const request = page.request;
        let submission;
        page.request = (...args) => submission = request(...args);
        field("details").onsubmit({ preventDefault() {} });
        await submission;
        assert.ok(saved);
        assert.equal(field("quick-title").value, "Buy milk");
        assert.equal(field("draft-warning").textContent, "");
        assert.equal(field("heading").textContent, failed ? "Work" : "Home");
        if (failed) assert.match(field("error").textContent, /Saved/);
        let draft;
        page.request = (_, body) => { draft = body; };
        field("quick").onsubmit({ preventDefault() {} });
        assert.equal(draft?.changes.list, failed ? work.id : home.id);
    });
}

for (const [file, endpoint] of [["tasks/web.js", "tasks/login"], ["account/account.js", "me/login"]]) {
    test(file + " distinguishes rate limiting, server errors, connectivity and expired sessions", async () => {
        const { page, field } = timedPage(file);
        for (const [failure, key] of [[429, "busy"], [503, "signInError"], [new TypeError(), "failed"]]) {
            page.api = async () => { throw failure; };
            await page.request(endpoint, {});
            assert.equal(field("login-error").textContent, runInContext('t("' + key + '")', page));
        }
        runInContext('token = "mock"', page);
        page.api = async () => { throw 401; };
        await page.request(endpoint.split("/")[0]);
        assert.equal(field("login-error").textContent, "Your session has ended. Please sign in again.");
        field("language").onclick();
        assert.equal(field("login-error").textContent, "本次登录已失效，请重新登录。");
    });
}

test("compact account controls keep translated names when the header hides text", () => {
    const { field } = webPage("account/account.js");
    for (const id of ["language", "logout"]) {
        field(id).setAttribute = function(key, value) { this[key] = value; };
    }
    for (const [language, logout] of [["English", "退出登录"], ["简体中文", "Sign out"]]) {
        field("language").onclick();
        for (const [id, label] of Object.entries({ language, logout })) {
            assert.equal(field(id)["aria-label"], label);
            assert.equal(field(id).title, label);
        }
    }
});

test("the history count belongs to the localized expand action", () => {
    for (const [language, show, hide] of [["en", "Show all (7)", "Show less"], ["zh", "展开全部（7）", "收起"]]) {
        const { page, field } = webPage("account/account.js", { navigator: { language } });
        field("history").scrollIntoView = () => {};
        page.document.createDocumentFragment = page.document.createElement = () => ({ append() {} });
        runInContext('profile = { events: Array(7).fill({ action: "login", at: 1 }) }', page);
        page.renderHistory();
        assert.equal(field("more").textContent, show);
        field("more").onclick();
        assert.equal(field("more").textContent, hide);
    }
});

test("the account page counts separate sessions from the same platform", () => {
    const { page, field } = webPage("account/account.js");
    const names = [];
    const buttons = [];
    page.document.createDocumentFragment = () => ({ append() {} });
    field("session").content = { firstElementChild: { cloneNode() {
        const label = {};
        names.push(label);
        return {
            querySelector(selector) {
                return selector === "strong" ? label : { setAttribute() {}, append() {} };
            },
            querySelectorAll: () => []
        };
    } } };
    page.document.createElement = () => {
        const button = { setAttribute(key, value) { this[key] = value; } };
        buttons.push(button);
        return button;
    };
    runInContext('profile = { sessions: ["web", "web", "web_tasks"].map((platform, i) => ({ platform, id: String(i) })) }', page);
    page.renderSessions();
    assert.equal(field("count").textContent, 3);
    assert.deepEqual(names.map(label => label.textContent), ["Account page", "Account page", "Dayplify Web"]);
    assert.deepEqual(buttons.map(button => button["aria-label"]), [
        "Sign out of Account page #0", "Sign out of Account page #1", "Sign out of Dayplify Web #2"
    ]);
});

test("admin storage details keep file counts and sizes together", () => {
    for (const [language, single, plural] of [["en", "1 file (1 KiB)", "2 files (1 KiB)"], ["zh", "1 个文件（1 KiB）", "2 个文件（1 KiB）"]]) {
        const { page, field } = timedPage("admin.js");
        if (language === "zh") field("language").onclick();
        field("status").dataset = {};
        runInContext('selectedId = "id"; overview = { accounts: [{ id: "id", username: "Demo" }] }', page);
        page.renderDetail("");
        assert.equal(field("attachments").textContent, "—");
        runInContext("details = { sessions: [], storage: { database_bytes: 0, attachment_bytes: 1024, attachment_count: 1 } }", page);
        page.renderDetail("");
        assert.equal(field("attachments").textContent, single);
        runInContext("details.storage.attachment_count = 2", page);
        page.renderDetail("");
        assert.equal(field("attachments").textContent, plural);
    }
});

for (const [open, cancel] of [["create", "dismiss"], ["registration", "cancel"]]) {
    test("admin refreshes an expired lock after cancelling " + open, () => {
        const { page, field, advance } = timedPage("admin.js");
        const loads = [];
        page.loadPage = index => loads.push(index);
        page.renderRows = () => {};
        runInContext(`
            overview = { accounts: [], page: 3, as_of: 100, next_unlock: 110 };
            updated = new Date();
            render();
        `, page);
        field(open).onclick();
        advance(2000);
        field(cancel).onclick();
        advance(7000);
        assert.deepEqual(loads, []);
        field(open).onclick();
        advance(2000);
        assert.deepEqual(loads, []);
        field(cancel).onclick();
        advance(0);
        assert.deepEqual(loads, [3]);
    });
}

for (const fieldName of ["filter", "search", "next"]) {
    test("failed admin " + fieldName + " keeps rows and retry page consistent with the filters", async () => {
        const { page, field, advance } = timedPage("admin.js");
        field("directory").removeAttribute = () => {};
        field("dashboard").contains = () => false;
        field("detail").querySelectorAll = () => [];
        page.URLSearchParams = URLSearchParams;
        page.renderRows = () => {};
        runInContext(`
            overview = { accounts: [{ username: "Alice", disabled: false }], page: 3 };
            updated = new Date();
            render();
        `, page);
        const queries = [];
        page.api = async (_, path) => {
            queries.push(new URLSearchParams(path.split("?")[1]));
            if (queries.length === 1) throw 503;
            return { page: Number(queries.at(-1).get("page")), accounts: [] };
        };
        if (fieldName === "filter") {
            field("filter").value = "disabled";
            field("filter").onchange();
        } else if (fieldName === "search") {
            field("search").value = "Bob";
            field("search").oninput();
        } else field("next").onclick();
        advance(250);
        await new Promise(setImmediate);
        assert.ok(field("error").textContent);
        assert.equal(field("filters").hidden, false);
        const changed = fieldName !== "next";
        assert.equal(field("directory").hidden, changed);
        await field("refresh").onclick();
        assert.equal(queries[1].get("page"), changed ? "1" : "3");
        if (changed) assert.equal(queries[1].toString(), queries[0].toString());
        assert.equal(field("directory").hidden, false);
        assert.equal(field("error").textContent, "");
    });
}

test("admin distinguishes unconfirmed writes from a failed refresh after a confirmed write", async () => {
    const { page, field } = timedPage("admin.js");
    field("directory").removeAttribute = () => {};
    field("dashboard").contains = () => false;
    field("detail").querySelectorAll = () => [];
    page.URLSearchParams = URLSearchParams;
    page.renderRows = () => {};
    runInContext("applyOverview({ page: 1, accounts: [] })", page);
    for (const [status, expected] of [[429, "busy"], [503, "stale"], [204, "savedError"]]) {
        page.api = async (_, path, method) => {
            if (method !== "POST") throw 503;
            if (status !== 204) throw status;
        };
        await page.refresh("registration_closed", "registration", { open: false });
        assert.equal(field("error").textContent, runInContext('t("' + expected + '")', page));
    }
    field("language").onclick();
    assert.match(field("error").textContent, /更改已保存.*刷新/);
});

test("closing a pending admin retry cannot present a stale account as refreshed", async () => {
    const { page, field } = timedPage("admin.js");
    field("directory").removeAttribute = () => {};
    field("dashboard").contains = field("detail").contains = () => false;
    field("detail").querySelectorAll = () => [];
    page.URLSearchParams = URLSearchParams;
    page.renderRows = page.renderDetail = () => {};
    runInContext(`
        applyOverview({ page: 1, accounts: [{ id: "a", disabled: false }] });
        selectedId = "a";
        detail.showModal();
    `, page);
    page.api = async (_, path, method) => { if (method !== "POST") throw 503; };
    await page.refresh("disable", "accounts/a/status", { disabled: true });
    const warning = field("error").textContent;
    assert.match(warning, /Changes saved.*Refresh/);
    let finish;
    page.api = () => new Promise(resolve => { finish = resolve; });
    const retry = field("reload-detail").onclick();
    assert.equal(field("close").disabled, false);
    field("close").onclick();
    finish({ page: 1, accounts: [{ id: "a", disabled: true }] });
    await retry;
    assert.equal(runInContext("overview.accounts[0].disabled", page), false);
    assert.equal(field("error").textContent, warning);
    assert.equal(field("create").disabled, true);
    page.api = async () => ({ page: 1, accounts: [{ id: "a", disabled: true }] });
    await field("refresh").onclick();
    assert.equal(field("error").textContent, "");
    assert.equal(field("create").disabled, false);
    assert.equal(runInContext("overview.accounts[0].disabled", page), true);
});

for (const pane of ["detail", "history"]) {
    test("admin does not pair a fresh overview with stale " + pane + " after a partial reload", async () => {
        const { page, field } = timedPage("admin.js");
        field("directory").removeAttribute = () => {};
        field("dashboard").contains = field("detail").contains = () => false;
        field("detail").querySelectorAll = () => [];
        page.URLSearchParams = URLSearchParams;
        page.renderRows = () => {};
        page.renderHistory = () => {};
        page.renderDetail = () => {};
        runInContext(`
            applyOverview({ page: 1, accounts: [{ id: "a", active_sessions: 1 }] });
            if ("${pane}" === "detail") {
                selectedId = "a";
                detail.showModal();
                details = { sessions: [{ id: "ended" }] };
            } else {
                historyVisible = true;
                events = [{ action: "registration_open" }];
            }
        `, page);
        let retry = false;
        page.api = async (_, path, method) => {
            if (method === "POST") return;
            if (path.startsWith("overview?")) return { page: 1, accounts: [{ id: "a", active_sessions: 0 }] };
            if (!retry) throw 503;
            return { events: [{ action: "registration_closed" }], sessions: [] };
        };
        if (pane === "detail") await page.refresh("revoke", "accounts/a/revoke");
        else await page.refresh("registration_closed", "registration", { open: false });
        assert.match(field("error").textContent, /Changes saved.*Refresh/);
        assert.equal(runInContext("overview.accounts[0].active_sessions", page), 0);
        if (pane === "detail") assert.equal(runInContext("details", page), undefined);
        else assert.equal(runInContext("events.length", page), 0);
        retry = true;
        await page.refresh();
        assert.equal(field("error").textContent, "");
        if (pane === "detail") assert.equal(runInContext("details.sessions.length", page), 0);
        else assert.equal(runInContext("events[0].action", page), "registration_closed");
    });
}
