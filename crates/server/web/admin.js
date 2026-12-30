const strings = {
    server: ["Sync server", "同步服务"],
    language: ["简体中文", "English"],
    signIn: ["Admin sign-in", "管理员登录"],
    token: ["Admin token", "管理员令牌"],
    placeholder: ["Enter your admin token", "输入管理员令牌"],
    enter: ["Open dashboard", "进入管理页面"],
    help: ["Where do I find the token?", "在哪里查看令牌？"],
    hint: [
        "Use the contents of the file configured in DAYPLIFY_ADMIN_TOKEN_FILE or the value of DAYPLIFY_ADMIN_TOKEN on this server. Your Dayplify account password won’t work here. Refreshing the page clears the token.",
        "请使用服务器上 DAYPLIFY_ADMIN_TOKEN_FILE 指定的文件内容，或 DAYPLIFY_ADMIN_TOKEN 的值。此处不能使用 Dayplify 账号密码。刷新页面会清除令牌。"
    ],
    insecure: ["Use HTTPS or open this page on localhost to protect your token.", "请使用 HTTPS 或通过本机 localhost 访问，以保护令牌。"],
    unauthorized: ["Check the admin token and try again.", "请检查管理员令牌后重试。"],
    unavailable: ["Web administration is unavailable. Check the server configuration.", "Web 管理不可用，请检查服务器配置。"],
    failed: ["Couldn’t load server data. Try again.", "无法获取服务器数据，请重试。"],
    invalid: ["Check the submitted values and try again.", "提交的内容无效，请检查后重试。"],
    conflict: ["That username is already in use.", "该用户名已被使用。"],
    missing: ["The account or session no longer exists. Refresh and try again.", "账号或会话已不存在，请刷新后重试。"],
    busy: ["Too many requests. Please wait and try again.", "请求过于频繁，请稍后再试。"],
    stale: ["Couldn’t verify the latest state. Refresh the overview before trying again.", "无法确认更改结果，请刷新概览后再试。"],
    savedError: ["Changes saved, but the page couldn’t refresh. Select Refresh to see the latest data.", "更改已保存，但刷新失败。请点击“刷新”查看最新内容。"],
    loading: ["Connecting…", "正在连接…"],
    logout: ["Sign out", "退出登录"],
    overview: ["Server overview", "服务器概览"],
    refresh: ["Refresh", "刷新"],
    total: ["Total accounts", "账号总数"],
    limit: ["Limit {number}", "上限 {number} 个"],
    full: ["Account limit reached", "已达账号上限"],
    sessions: ["Active sessions", "有效会话"],
    registration: ["New registrations", "新账号注册"],
    open: ["Open", "已开放"],
    closed: ["Closed", "已关闭"],
    accounts: ["Accounts", "账号管理"],
    activity: ["Activity log", "操作记录"],
    retention: ["Last 200 admin actions", "最近 200 条管理操作"],
    noActivity: ["No admin activity yet", "还没有管理操作记录"],
    time: ["Local time", "本地时间"],
    action: ["Action", "操作"],
    target: ["Account", "账号"],
    search: ["Search username or ID", "搜索用户名或账号 ID"],
    searchHint: ["Username or ID", "用户名或账号 ID"],
    range: ["{start}–{end} of {total}", "第 {start} 至 {end} 条，共 {total} 条"],
    previous: ["Previous page", "上一页"],
    next: ["Next page", "下一页"],
    page: ["Page number, press Enter to go", "输入页码，按回车跳转"],
    browser: ["Account page", "个人中心"],
    webTasks: ["Dayplify Web", "网页版任务"],
    username: ["Username", "用户名"],
    id: ["Account ID", "账号 ID"],
    status: ["Status", "状态"],
    all: ["All statuses", "全部状态"],
    enabled: ["Enabled", "正常"],
    disabled: ["Disabled", "已停用"],
    locked: ["Locked", "临时锁定"],
    lockMessage: ["Sign-in locked until {time} after repeated failed attempts.", "多次登录失败，已临时锁定至 {time}。"],
    unlock: ["Unlock", "解除锁定"],
    last: ["Last sign-in", "上次登录"],
    created: ["Created", "创建时间"],
    database: ["Database size", "数据库大小"],
    attachments: ["Attachments", "附件"],
    files: ["{count} files ({size})", "{count} 个文件（{size}）"],
    singleFile: ["1 file ({size})", "1 个文件（{size}）"],
    count: ["Sessions", "会话数"],
    actions: ["Actions", "操作"],
    manage: ["Manage", "管理"],
    manageAccount: ["Manage account “{user}”", "管理账号“{user}”"],
    close: ["Close", "关闭"],
    create: ["Create account", "新建账号"],
    createHint: ["This account can sign in even when public registration is closed.", "无需开放注册，新账号创建后即可登录。"],
    newPassword: ["New password", "新密码"],
    repeat: ["Confirm password", "确认密码"],
    usernameRule: ["3–32 letters (A–Z, a–z), digits, dots, hyphens or underscores.", "3 至 32 位英文字母、数字、点、连字符或下划线。"],
    passwordRule: ["Use 8–128 characters.", "请输入 8 至 128 个字符。"],
    mismatch: ["The passwords don’t match.", "两次输入的密码不一致。"],
    reset: ["Reset password", "重置密码"],
    resetHint: ["Changing the password for {user} ends all their sessions and clears any temporary lock. The account’s enabled or disabled status stays the same.", "重置 {user} 的密码将撤销所有会话并解除临时锁定。已停用的账号仍会保持停用。"],
    disable: ["Disable account", "停用账号"],
    disableTitle: ["Disable this account?", "停用这个账号？"],
    disableHint: ["All sessions for {user} will end. Sign-in and sync will be blocked until you enable the account again. Tasks and attachments will be kept.", "将撤销 {user} 的所有会话。重新启用前无法登录或同步。任务和附件会保留。"],
    enable: ["Enable account", "启用账号"],
    enableTitle: ["Enable this account?", "重新启用这个账号？"],
    enableHint: ["{user} can sign in again with their password once any temporary lock expires. Revoked sessions stay signed out.", "{user} 可使用密码重新登录。如有临时锁定，仍需等待或解除锁定。已撤销的会话不会恢复。"],
    noSessions: ["No active sessions", "暂无有效会话"],
    issued: ["Issued", "签发时间"],
    expires: ["Expires", "到期时间"],
    revokeOne: ["Revoke", "撤销"],
    oneTitle: ["Revoke this session?", "撤销这个会话？"],
    oneHint: ["{user} will need to sign in again for session {session}. Other sessions will remain active.", "撤销 {user} 的会话 {session} 后，该会话需要重新登录。其他会话不受影响。"],
    revoke: ["Revoke all", "全部撤销"],
    revokeTitle: ["Revoke all sessions?", "撤销所有会话？"],
    revokeHint: [
        "All devices signed in as {user} will need to sign in again to sync. Their tasks and attachments will be kept.",
        "账号 {user} 的所有设备都需要重新登录才能同步。任务和附件会保留。"
    ],
    openTitle: ["Open registration?", "开放注册？"],
    openHint: ["Anyone who can reach this server will be able to create an account.", "所有能访问本服务器的人都可以注册账号。"],
    allow: ["Open registration", "开放注册"],
    cancel: ["Cancel", "取消"],
    empty: ["No accounts yet", "还没有账号"],
    invite: ["Users can now register in the Dayplify app.", "用户现在可以在 Dayplify 客户端中注册。"],
    first: ["Create an account above or open registration for the Dayplify app.", "点击上方的“新建账号”，或开放注册供客户端自行注册。"],
    noMatch: ["No matching accounts", "没有匹配的账号"],
    trySearch: ["Try a different status, username or account ID.", "请尝试其他状态、用户名或账号 ID。"],
    saving: ["Saving…", "正在保存…"],
    reading: ["Refreshing…", "正在刷新…"],
    createDone: ["Account created", "已创建账号"],
    reset_passwordDone: ["Password reset", "已重置密码"],
    disableDone: ["Account disabled", "已停用账号"],
    enableDone: ["Account enabled", "已启用账号"],
    unlockDone: ["Account unlocked", "已解除锁定"],
    revokeDone: ["All sessions revoked", "已撤销所有会话"],
    revoke_sessionDone: ["Session revoked", "已撤销单个会话"],
    registration_openDone: ["Registration opened", "已开放注册"],
    registration_closedDone: ["Registration closed", "已关闭注册"],
    updated: ["Last updated at {time}", "上次刷新 {time}"]
};

const byId = id => document.getElementById(id);
const secure = window.isSecureContext && (location.protocol === "https:" ||
    (location.protocol === "http:" && ["127.0.0.1", "[::1]", "localhost"].includes(location.hostname)));
let chinese = /^zh\b/i.test(navigator.language);
const t = key => strings[key][chinese ? 1 : 0];
const login = byId("login");
const dashboard = byId("dashboard");
const input = byId("token");
const search = byId("search");
const filter = byId("filter");
const directory = byId("directory");
const pageNumber = byId("page");
const registration = byId("registration");
const detail = byId("detail");
const editor = byId("editor");
const confirmation = byId("confirmation");
const form = byId("account-form");
const password = byId("password");
const repeat = byId("repeat");
const username = byId("username");

let token = "";
let overview;
let loadedSearch = "";
let loadedStatus = "";
let selectedId;
let details;
let events = [];
let historyVisible = false;
let updated;
let error;
let notice;
let pending;
let paging;
let debounce;
let lockTimer;

const selected = () => overview.accounts.find(account => account.id === selectedId)
    ?? (overview.focused_account?.id === selectedId ? overview.focused_account : undefined);
const accountPath = () => "accounts/" + encodeURIComponent(selectedId);
const date = (value, seconds = false) => value == null ? "—" : new Date(value * 1000).toLocaleString(
    document.documentElement.lang, { dateStyle: "medium", timeStyle: seconds ? "medium" : "short" }
);

function size(bytes) {
    const units = ["B", "KiB", "MiB", "GiB", "TiB"];
    let unit = 0;
    while (bytes >= 1024 && unit < units.length - 1) {
        bytes /= 1024;
        unit++;
    }
    return bytes.toLocaleString(document.documentElement.lang, { maximumFractionDigits: 1 }) + " " + units[unit];
}

function stateOf(account) {
    if (account.disabled) return "disabled";
    return account.locked_until ? "locked" : "enabled";
}

function badge(target, account) {
    target.dataset.status = stateOf(account);
    target.textContent = t(target.dataset.status);
}

// A lock expiring on another page also changes counts and page boundaries.
// Recheck the original deadline when a dialog closes, even if the timer fired
// while it was open. Use the server's clock to tolerate skewed clients.
function scheduleUnlock() {
    clearTimeout(lockTimer);
    if (!overview?.next_unlock || error || pending || paging || historyVisible || editor.open || confirmation.open) return;
    const next = updated.getTime() + (overview.next_unlock - overview.as_of) * 1000;
    lockTimer = setTimeout(() => {
        if (editor.open || confirmation.open || pending || paging) return;
        if (detail.open) refresh();
        else loadPage(overview.page);
    }, Math.min(Math.max(next - Date.now() + 100, 0), 2147483647));
}

function render() {
    scheduleUnlock();
    document.documentElement.lang = chinese ? "zh-Hans" : "en";
    document.title = "Dayplify · " + t(overview ? "overview" : "signIn");
    document.querySelectorAll("[data-text]").forEach(el => el.textContent = t(el.dataset.text));
    document.querySelectorAll("[data-label]").forEach(el => el.setAttribute("aria-label", t(el.dataset.label)));
    input.placeholder = t("placeholder");
    search.placeholder = t("searchHint");
    login.hidden = !!overview;
    dashboard.hidden = byId("logout").hidden = !overview;
    input.disabled = byId("submit").disabled = !!pending || !secure;
    byId("login-error").textContent = error && !overview ? t(error) : "";
    if (!overview) {
        if (pending) byId("submit").querySelector("span").textContent = t("loading");
        return;
    }

    const { registration_open: open } = overview;
    byId("error").textContent = error ? t(error) : "";
    byId("version").textContent = "v" + overview.version;
    byId("total").textContent = overview.total_accounts;
    const full = overview.max_accounts != null && overview.total_accounts >= overview.max_accounts;
    byId("capacity").hidden = overview.max_accounts == null;
    byId("capacity").textContent = full ? t("full") : t("limit").replace("{number}", overview.max_accounts);
    byId("sessions").textContent = overview.active_sessions;
    byId("locked-count").textContent = overview.locked_accounts;
    byId("disabled-count").textContent = overview.disabled_accounts;
    byId("policy").textContent = t(open ? "open" : "closed");
    registration.setAttribute("aria-checked", open);
    registration.disabled = !!error;
    byId("create").disabled = !!error || full;
    byId("accounts").setAttribute("aria-pressed", !historyVisible);
    byId("activity").setAttribute("aria-pressed", historyVisible);
    byId("filters").hidden = historyVisible;
    directory.hidden = historyVisible || !matchesFilters();
    byId("retention").hidden = byId("history").hidden = !historyVisible;

    const message = notice ? t(notice + "Done") : t("updated").replace("{time}", updated.toLocaleTimeString(document.documentElement.lang));
    byId("updated").textContent = message;
    if (historyVisible) renderHistory();
    else renderRows();
    if (detail.open) renderDetail(message);
}

function renderRows() {
    const { accounts, page, page_size: size, matched_accounts: total } = overview;
    const filtered = !!(search.value.trim() || filter.value);
    const offset = (page - 1) * size;
    byId("pagination").hidden = total <= size && !(filtered && total > 0);
    byId("range").textContent = total ? t("range").replace("{start}", offset + 1)
        .replace("{end}", offset + accounts.length).replace("{total}", total) : "";
    byId("pages").hidden = total <= size;
    byId("previous").disabled = page === 1;
    byId("next").disabled = page * size >= total;
    pageNumber.value = page;
    byId("page-count").textContent = "/ " + Math.ceil(total / size);
    const empty = byId("empty");
    empty.hidden = accounts.length > 0;
    empty.querySelector("h3").textContent = t(filtered ? "noMatch" : "empty");
    empty.querySelector("p").textContent = t(filtered ? "trySearch" : overview.registration_open ? "invite" : "first");
    const rows = document.createDocumentFragment();
    for (const account of accounts) {
        const row = byId("row").content.firstElementChild.cloneNode(true);
        const name = row.querySelector(".user");
        name.firstElementChild.textContent = account.username[0].toUpperCase();
        name.lastElementChild.textContent = account.username;
        badge(row.querySelector(".badge"), account);
        row.cells[2].textContent = date(account.last_login);
        row.cells[3].textContent = account.active_sessions;
        const manage = row.querySelector("button");
        manage.dataset.id = account.id;
        manage.querySelector("span").textContent = t("manage");
        manage.setAttribute("aria-label", t("manageAccount").replace("{user}", () => account.username));
        manage.onclick = () => {
            if (pending) return;
            selectedId = account.id;
            detail.showModal();
            detail.scrollTop = 0;
            refresh();
        };
        rows.append(row);
    }
    byId("rows").replaceChildren(rows);
}

function renderHistory() {
    byId("no-activity").hidden = pending || events.length > 0 || !!error;
    const rows = document.createDocumentFragment();
    for (const event of events) {
        const row = document.createElement("tr");
        row.insertCell().textContent = date(event.at, true);
        const key = event.action + "Done";
        row.insertCell().textContent = Object.hasOwn(strings, key) ? t(key) : event.action;
        row.insertCell().textContent = event.username ?? "—";
        rows.append(row);
    }
    byId("events").replaceChildren(rows);
}

function renderDetail(message) {
    const account = selected();
    byId("name").textContent = account.username;
    byId("initial").textContent = account.username[0].toUpperCase();
    byId("uuid").textContent = account.id;
    byId("created").textContent = date(account.created_at);
    byId("last").textContent = date(account.last_login);
    badge(byId("status"), account);
    byId("detail-message").textContent = message;
    byId("detail-error").textContent = error ? t(error) : "";
    byId("lock").hidden = stateOf(account) !== "locked";
    byId("lock-message").textContent = t("lockMessage").replace("{time}", date(account.locked_until, true));
    const status = byId("change-status");
    status.querySelector("span").textContent = t(account.disabled ? "enable" : "disable");
    status.classList.toggle("warning", !account.disabled);

    const storage = details?.storage;
    byId("database").textContent = storage ? size(storage.database_bytes) : "—";
    if (storage) {
        const files = storage.attachment_count === 1 ? t("singleFile") : t("files").replace("{count}", storage.attachment_count);
        byId("attachments").textContent = files.replace("{size}", size(storage.attachment_bytes));
    } else {
        byId("attachments").textContent = "—";
    }
    byId("session-count").textContent = details?.sessions.length ?? account.active_sessions;
    byId("no-sessions").hidden = details?.sessions.length !== 0;
    byId("revoke-all").disabled = !!error || !details?.sessions.length;
    byId("reset").disabled = byId("unlock").disabled = status.disabled = !!error;
    const list = byId("session-list");
    list.replaceChildren();
    for (const session of details?.sessions ?? []) {
        const item = document.createElement("li");
        const summary = document.createElement("div");
        const label = document.createElement("strong");
        const issued = document.createElement("p");
        const expiry = document.createElement("p");
        const revoke = document.createElement("button");
        const platform = {
            windows: "Windows", macos: "macOS", ios: "iOS", android: "Android", linux: "Linux",
            web: t("browser"), web_tasks: t("webTasks")
        }[session.platform];
        const code = (platform ? platform + " " : "") + "#" + session.id.slice(0, 8);
        label.textContent = code;
        issued.textContent = t("issued") + " " + date(session.issued_at, true);
        expiry.textContent = t("expires") + " " + date(session.expires, true);
        revoke.textContent = t("revokeOne");
        revoke.disabled = !!error;
        revoke.setAttribute("aria-label", t("revokeOne") + " " + code);
        revoke.setAttribute("aria-haspopup", "dialog");
        revoke.onclick = () => ask("one", "revokeOne", "revoke_session",
            accountPath() + "/sessions/" + encodeURIComponent(session.id) + "/revoke", undefined, code);
        summary.append(label, issued, expiry);
        item.append(summary, revoke);
        list.append(item);
    }
}

function closeDetail() {
    const id = selectedId;
    // Closing a slow read should return control to the dashboard immediately.
    if (pending && !byId("close").disabled) {
        pending.abort();
        pending = undefined;
        busy(false);
    }
    selectedId = details = undefined;
    detail.close();
    render();
    const row = [...document.querySelectorAll(".manage")].find(button => button.dataset.id === id);
    (row ?? byId("accounts")).focus();
}

function closeEditor() {
    form.reset();
    byId("form-error").textContent = "";
    editor.close();
}

function signOut(reason) {
    cancelPage();
    pending?.abort();
    pending = overview = updated = notice = details = selectedId = undefined;
    events = [];
    historyVisible = false;
    error = secure ? reason : "insecure";
    loadedSearch = loadedStatus = "";
    token = input.value = search.value = filter.value = pageNumber.value = "";
    confirmation.close();
    byId("confirm").onclick = null;
    closeEditor();
    detail.close();
    busy(false);
    for (const id of ["rows", "events", "session-list", "name", "uuid", "initial", "last", "created",
        "database", "attachments", "lock-message", "consequence", "editor-note", "status", "session-count",
        "total", "capacity", "sessions", "locked-count", "disabled-count", "range", "page-count", "version", "policy",
        "updated", "detail-message", "detail-error", "error"]) {
        byId(id).replaceChildren();
    }
    byId("credentials").querySelector("details").open = false;
    render();
    input.focus();
}

async function api(request, path, method = "GET", body) {
    const headers = { Authorization: "Bearer " + token };
    if (body) headers["Content-Type"] = "application/json";
    const response = await fetch("api/" + path, {
        headers, method, body: JSON.stringify(body), signal: request.signal,
        credentials: "omit", redirect: "error", cache: "no-store"
    });
    if (!response.ok) throw response.status;
    if (method === "GET") return response.json();
}

function overviewPath(page) {
    const query = new URLSearchParams({ page });
    if (search.value.trim()) query.set("q", search.value.trim());
    if (filter.value) query.set("status", filter.value);
    if (selectedId) query.set("focus", selectedId);
    return "overview?" + query;
}

// Only a successful response associates the current filters with these rows.
// After a failed search keep the controls usable, but never present the old
// accounts or use their page number for a different query.
function matchesFilters() {
    return loadedSearch === search.value.trim() && loadedStatus === filter.value;
}

function applyOverview(next) {
    overview = next;
    updated = new Date();
    loadedSearch = search.value.trim();
    loadedStatus = filter.value;
}

function cancelPage() {
    clearTimeout(debounce);
    paging?.abort();
    paging = undefined;
    directory.inert = false;
    directory.removeAttribute("aria-busy");
}

// Keep the search field usable while a page loads. A later keystroke, refresh,
// mutation or sign-out supersedes this read, including responses already decoded.
function loadPage(page, delay = 0, jump = false) {
    if (pending || !overview) return;
    cancelPage();
    clearTimeout(lockTimer);
    const request = paging = new AbortController();
    directory.inert = true;
    directory.setAttribute("aria-busy", "true");
    debounce = setTimeout(async () => {
        const timeout = setTimeout(() => request.abort(), 20000);
        try {
            const next = await api(request, overviewPath(page));
            if (paging !== request) return;
            applyOverview(next);
            error = notice = undefined;
        } catch (status) {
            if (paging !== request) return;
            if (status === 401) return signOut("unauthorized");
            error = status === 429 ? "busy" : "failed";
        } finally {
            clearTimeout(timeout);
            if (paging === request) {
                cancelPage();
                render();
                if (jump && document.activeElement === document.body && !error) {
                    byId("account-table").focus({ preventScroll: true });
                    byId("account-table").scrollIntoView({ block: "start" });
                }
            }
        }
    }, delay);
}

function busy(saving) {
    const active = !!pending;
    dashboard.inert = active;
    dashboard.setAttribute("aria-busy", active);
    detail.setAttribute("aria-busy", active);
    for (const button of detail.querySelectorAll("button")) {
        if (button.id !== "close") button.disabled = active;
    }
    byId("revoke-all").disabled = active || !details?.sessions.length;
    byId("close").disabled = active && saving;
    for (const field of form.elements) field.disabled = active;
    if (active) {
        const message = t(saving ? "saving" : "reading");
        if (editor.open) byId("save").textContent = message;
        else if (detail.open) byId("detail-message").textContent = message;
        else byId("updated").textContent = message;
    }
}

// Keep at most one request sequence in flight. Re-read the affected views after
// every mutation so the controls reflect the server's final state.
async function refresh(action, path, body) {
    if (pending) return;
    let page = paging || !matchesFilters() ? 1 : overview?.page ?? 1;
    cancelPage();
    const signingIn = !overview;
    const request = pending = new AbortController();
    const timeout = setTimeout(() => request.abort(), 20000);
    const focus = document.activeElement;
    let saved = false;
    // Closing the detail dialog can cancel this read. Keep a stale overview
    // marked as such until a replacement actually arrives.
    if (signingIn) error = undefined;
    notice = undefined;
    render();
    busy(!!action);
    try {
        if (action) {
            await api(request, path, "POST", body);
            if (pending !== request) return;
            saved = true;
            if (editor.open) closeEditor();
            if (action === "create") {
                historyVisible = false;
                page = 1;
                filter.value = "";
                search.value = overview.total_accounts >= overview.page_size ? body.username : "";
            }
        }
        const next = await api(request, overviewPath(page));
        if (pending !== request) return;
        applyOverview(next);
        error = undefined;
        // A failed follow-up read must not pair the new counts and refresh
        // time with sessions or history from the previous overview.
        if (detail.open) {
            details = undefined;
            if (!selected()) throw 404;
            const data = await api(request, accountPath());
            if (pending === request && detail.open) details = data;
        } else if (historyVisible) {
            events = [];
            const data = await api(request, "events");
            if (pending === request) events = data.events;
        }
        if (pending === request) notice = action;
    } catch (status) {
        if (pending !== request) return;
        if (status === 401) return signOut("unauthorized");
        if (signingIn) token = "";
        const reason = {
            400: "invalid", 404: signingIn ? "unavailable" : "missing",
            409: "conflict", 422: "invalid", 429: "busy", 507: "full"
        }[status];
        if (editor.open && reason && !saved) {
            byId("form-error").textContent = t(reason);
        } else {
            if (editor.open) closeEditor();
            error = saved ? "savedError" : reason ?? (action ? "stale" : "failed");
        }
    } finally {
        clearTimeout(timeout);
        if (pending === request) {
            pending = undefined;
            busy(false);
            if (detail.open && !selected()) closeDetail();
            else render();
            if (!overview) input.focus();
            else if (signingIn) byId("heading").focus();
            else if (editor.open) {
                byId("save").textContent = t(selectedId ? "reset" : "create");
                (byId("form-error").textContent === t("conflict") ? username : password).focus();
            } else if (detail.open) {
                if (detail.contains(focus) && focus.isConnected && !focus.disabled) focus.focus();
                else byId("close").focus({ preventScroll: true });
            } else if (action === "create") byId("create").focus();
            else if (dashboard.contains(focus)) focus.focus({ preventScroll: true });
        }
    }
}

function ask(type, label, action, path, body, session = "") {
    const confirm = byId("confirm");
    confirm.classList.toggle("danger", !["open", "enable"].includes(type));
    confirm.textContent = t(label);
    byId("question").textContent = t(type + "Title");
    byId("consequence").textContent = t(type + "Hint")
        .replace("{user}", selected()?.username ?? "").replace("{session}", session);
    confirm.onclick = () => {
        confirmation.close();
        refresh(action, path, body);
    };
    confirmation.showModal();
}

function editCredentials() {
    const reset = !!selectedId;
    byId("editor-title").textContent = byId("save").textContent = t(reset ? "reset" : "create");
    byId("editor-note").textContent = reset ? t("resetHint").replace("{user}", selected().username) : t("createHint");
    byId("username-group").hidden = reset;
    byId("form-error").textContent = "";
    editor.showModal();
    (reset ? password : username).focus();
}

form.onsubmit = event => {
    event.preventDefault();
    if (pending || !secure) return;
    const name = username.value.trim();
    const length = [...password.value].length;
    const invalid = (field, reason) => {
        byId("form-error").textContent = t(reason);
        field.focus();
    };
    if (!selectedId && !/^[A-Za-z0-9_.-]{3,32}$/.test(name)) return invalid(username, "usernameRule");
    if (length < 8 || length > 128) return invalid(password, "passwordRule");
    if (password.value !== repeat.value) return invalid(repeat, "mismatch");
    const body = { password: password.value };
    password.value = repeat.value = "";
    byId("form-error").textContent = "";
    if (selectedId) refresh("reset_password", accountPath() + "/password", body);
    else refresh("create", "accounts", { ...body, username: name });
};

byId("credentials").onsubmit = event => {
    event.preventDefault();
    if (!secure || pending) return;
    token = input.value.trim();
    input.value = "";
    if (!/^[A-Za-z0-9._~-]{32,256}$/.test(token)) return signOut("unauthorized");
    refresh();
};
byId("language").onclick = () => {
    chinese = !chinese;
    render();
};
byId("logout").onclick = () => signOut();
byId("refresh").onclick = byId("reload-detail").onclick = () => refresh();
byId("cancel").onclick = () => confirmation.close();
confirmation.onclose = () => {
    byId("confirm").onclick = null;
    scheduleUnlock();
};
registration.onclick = () => {
    if (overview.registration_open) refresh("registration_closed", "registration", { open: false });
    else ask("open", "allow", "registration_open", "registration", { open: true });
};
byId("accounts").onclick = () => {
    historyVisible = false;
    render();
};
byId("activity").onclick = () => {
    historyVisible = true;
    events = [];
    refresh();
};
search.oninput = () => loadPage(1, 250);
search.onkeydown = event => {
    if (event.key === "Enter" && !event.isComposing) loadPage(1);
};
filter.onchange = () => loadPage(1);
byId("previous").onclick = () => loadPage(overview.page - 1, 0, true);
byId("next").onclick = () => loadPage(overview.page + 1, 0, true);
byId("pages").onsubmit = event => {
    event.preventDefault();
    loadPage(Math.max(1, Math.min(Number(pageNumber.value), Math.ceil(overview.matched_accounts / overview.page_size))), 0, true);
};
byId("create").onclick = byId("reset").onclick = editCredentials;
byId("dismiss").onclick = closeEditor;
editor.onclose = scheduleUnlock;
editor.oncancel = event => {
    event.preventDefault();
    if (!pending) closeEditor();
};
byId("close").onclick = closeDetail;
detail.oncancel = event => {
    event.preventDefault();
    if (!byId("close").disabled) closeDetail();
};
byId("change-status").onclick = () => {
    const action = selected().disabled ? "enable" : "disable";
    ask(action, action, action, accountPath() + "/status", { disabled: !selected().disabled });
};
byId("unlock").onclick = () => refresh("unlock", accountPath() + "/unlock");
byId("revoke-all").onclick = () => ask("revoke", "revoke", "revoke", accountPath() + "/revoke");
document.querySelectorAll(".hostname").forEach(el => el.textContent = location.host);
window.addEventListener("pagehide", () => signOut());
if (!secure) error = "insecure";
render();
