const strings = {
    account: ["My account", "个人账号"],
    language: ["简体中文", "English"],
    signIn: ["Account sign-in", "个人账号登录"],
    username: ["Username", "用户名"],
    password: ["Password", "密码"],
    enter: ["Sign in", "登录"],
    intro: [
        "Use your Dayplify sync account to review sign-ins, manage sessions and change your password. This page signs you out after 30 minutes or when you reload it.",
        "使用 Dayplify 同步账号登录，查看登录记录、管理会话和修改密码。30 分钟后或重新加载页面时需要重新登录。"
    ],
    insecure: ["Use HTTPS or open this page on localhost to sign in.", "请使用 HTTPS 或通过本机 localhost 访问后登录。"],
    unauthorized: ["Check your username and password and try again.", "请检查用户名和密码后重试。"],
    expired: ["Your session has ended. Please sign in again.", "本次登录已失效，请重新登录。"],
    unavailable: ["Account sign-in is unavailable on this server.", "此服务器暂不支持个人账号登录。"],
    busy: ["Too many requests. Please wait and try again.", "请求过于频繁，请稍后再试。"],
    failed: ["Couldn’t connect to the server. Check your connection and try again.", "无法连接服务器，请检查网络后重试。"],
    signInError: ["Couldn’t sign in. Try again later.", "无法登录，请稍后重试。"],
    refreshFailed: ["Couldn’t load your account. Select Refresh to try again.", "无法获取账号信息，请点击“刷新”重试。"],
    stale: ["Couldn’t verify the result. Refresh to see the latest activity.", "无法确认操作结果，请刷新后查看最新记录。"],
    missing: ["That session has already ended. Refresh the list to continue.", "该会话已结束，请刷新列表。"],
    logoutFailed: [
        "This page cleared your sign-in, but the server didn’t confirm sign-out. Sign in again and end the old web session.",
        "已清除本页的登录信息，但服务器未确认退出。请重新登录并退出之前的网页会话。"
    ],
    loading: ["Signing in…", "正在登录…"],
    reading: ["Refreshing…", "正在刷新…"],
    saving: ["Saving…", "正在保存…"],
    logout: ["Sign out", "退出登录"],
    security: ["Sign-in history and security", "登录记录与安全"],
    refresh: ["Refresh", "刷新"],
    created: ["Joined {date}", "账号创建于 {date}"],
    sessions: ["Active sessions", "有效会话"],
    current: ["This session", "当前登录"],
    issued: ["Signed in", "登录时间"],
    expires: ["Expires", "到期时间"],
    lastActive: ["Last active", "最近活动"],
    browser: ["Account page", "个人中心"],
    webTasks: ["Dayplify Web", "网页版任务"],
    unknown: ["Unknown", "未知平台"],
    sessionHint: [
        "Each sign-in has its own session, even on the same device. Apps report their platform. Older sessions may have missing details.",
        "每次登录都是独立的会话，同一设备可能出现多次。平台由客户端报告，旧会话可能缺少部分信息。"
    ],
    history: ["Recent activity", "近期安全记录"],
    timeZone: ["Local time", "本地时间"],
    empty: ["No recent activity", "暂无记录"],
    more: ["Show all ({count})", "展开全部（{count}）"],
    less: ["Show less", "收起"],
    login: ["Signed in", "登录成功"],
    login_failed: ["Failed sign-in", "登录失败"],
    register: ["Account created", "已创建账号"],
    eventLogout: ["Signed out", "退出登录"],
    revoke_session: ["Session ended", "已退出单个会话"],
    revoke_others: ["Signed out of all other sessions", "已退出其他所有会话"],
    change_password: ["Password changed", "已修改密码"],
    admin_reset: ["Admin reset password", "管理员重置了密码"],
    admin_disable: ["Admin disabled account", "管理员停用了账号"],
    admin_enable: ["Admin enabled account", "管理员启用了账号"],
    admin_revoke: ["Admin ended session(s)", "管理员撤销了会话"],
    admin_unlock: ["Admin unlocked account", "管理员解除了锁定"],
    activity: ["Account activity", "账号活动"],
    revoke: ["Sign out", "退出登录"],
    revokeDevice: ["Sign out of {device}", "退出登录（{device}）"],
    revokeTitle: ["End this session?", "退出这次登录？"],
    revokeHint: [
        "{device} will need to sign in again. Data already saved on that device will remain there.",
        "{device} 需要重新登录，该设备已保存的本地数据会保留。"
    ],
    others: ["Sign out everywhere else", "退出其他所有登录"],
    othersTitle: ["Sign out everywhere else?", "退出其他所有登录？"],
    othersHint: [
        "Only this page will stay signed in. All apps, including the one that opened this page, will need to sign in again to sync. Local data will be kept.",
        "仅保留本页登录。所有客户端都需要重新登录才能同步，包括打开本页的客户端。设备上的本地数据会保留。"
    ],
    change: ["Change password", "修改密码"],
    passwordHint: [
        "This page will stay signed in. Your new password will be required everywhere else, including in the app that opened this page.",
        "修改后仅保留本页登录。其他设备和打开本页的客户端都需要使用新密码重新登录。"
    ],
    currentPassword: ["Current password", "当前密码"],
    newPassword: ["New password", "新密码"],
    repeat: ["Confirm new password", "确认新密码"],
    rule: ["Use 8–128 characters.", "请输入 8 至 128 个字符。"],
    same: ["Choose a different password.", "新密码不能与当前密码相同。"],
    mismatch: ["The new passwords don’t match.", "两次输入的新密码不一致。"],
    wrongPassword: ["Check your current password and try again.", "请检查当前密码后重试。"],
    cancel: ["Cancel", "取消"],
    save: ["Save password", "保存密码"]
};

const byId = id => document.getElementById(id);
const credentials = byId("credentials");
const form = byId("password-form");
const editor = byId("editor");
const confirmation = byId("confirmation");
const secure = window.isSecureContext && (location.protocol === "https:" ||
    (location.protocol === "http:" && ["127.0.0.1", "[::1]", "localhost"].includes(location.hostname)));
let chinese = /^zh\b/i.test(navigator.language);
const t = key => strings[key][chinese ? 1 : 0];
let token = "";
let profile;
let pending;
let expiryTimer;
let expanded = false;
let error;
let notice;

const platforms = new Map([
    ["windows", "Windows"], ["macos", "macOS"], ["ios", "iOS"], ["android", "Android"], ["linux", "Linux"]
]);
function platform(os) {
    if (os === "web") return t("browser");
    if (os === "web_tasks") return t("webTasks");
    return platforms.get(os) ?? t("unknown");
}
const shortId = session => "#" + session.id.slice(0, 8);
const date = seconds => seconds == null ? "—" : new Date(seconds * 1000).toLocaleString(
    document.documentElement.lang, { dateStyle: "medium", timeStyle: "medium" }
);

function deviceIcon(os) {
    if (os === "ios" || os === "android") return "M7 2h10a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1ZM11 18h2";
    if (os === "web" || os === "web_tasks") return "M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2ZM2 9h20M6 6.5h.1M9 6.5h.1";
    return "M4 3h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2ZM12 17v4m-5 0h10";
}

function renderSessions() {
    const sessions = [...profile.sessions].sort((a, b) => b.current - a.current ||
        (b.last_active ?? b.issued_at) - (a.last_active ?? a.issued_at));
    byId("count").textContent = sessions.length;
    byId("revoke-others").hidden = !sessions.some(s => !s.current);
    const list = document.createDocumentFragment();
    for (const session of sessions) {
        const row = byId("session").content.firstElementChild.cloneNode(true);
        const name = platform(session.platform);
        row.querySelector("path").setAttribute("d", deviceIcon(session.platform));
        row.querySelector("strong").textContent = name;
        row.querySelector("code").textContent = shortId(session);
        const times = [["issued", session.issued_at], ["lastActive", session.last_active], ["expires", session.expires]];
        row.querySelectorAll("dl div").forEach((pair, index) => {
            pair.firstElementChild.textContent = t(times[index][0]);
            pair.lastElementChild.textContent = date(times[index][1]);
        });
        const action = row.querySelector(".session-action");
        if (session.current) {
            row.className = "current";
            const badge = document.createElement("span");
            badge.textContent = t("current");
            action.append(badge);
        } else {
            const button = document.createElement("button");
            button.textContent = t("revoke");
            button.setAttribute("aria-haspopup", "dialog");
            button.setAttribute("aria-label", t("revokeDevice").replace("{device}", name + " " + shortId(session)));
            button.onclick = () => confirmSignOut(session);
            action.append(button);
        }
        list.append(row);
    }
    byId("sessions").replaceChildren(list);
}

function renderHistory() {
    const events = profile.events;
    const more = byId("more");
    const limit = 6;
    more.hidden = events.length <= limit;
    more.setAttribute("aria-expanded", expanded);
    more.textContent = expanded ? t("less") : t("more").replace("{count}", events.length);
    byId("no-events").hidden = events.length > 0;
    const list = document.createDocumentFragment();
    for (const event of expanded ? events : events.slice(0, limit)) {
        const item = document.createElement("li");
        if (event.action === "login_failed") item.className = "failed";
        if (event.action === "login" || event.action === "register") item.className = "success";
        const action = document.createElement("strong");
        const key = event.action === "logout" ? "eventLogout" : event.action;
        action.textContent = t(Object.hasOwn(strings, key) ? key : "activity");
        const device = document.createElement("span");
        device.textContent = event.platform ? platform(event.platform) : "—";
        const time = document.createElement("time");
        time.dateTime = new Date(event.at * 1000).toISOString();
        time.textContent = date(event.at);
        item.append(action, device, time);
        list.append(item);
    }
    byId("events").replaceChildren(list);
}

function render() {
    document.documentElement.lang = chinese ? "zh-Hans" : "en";
    document.title = "Dayplify · " + t(token ? "security" : "signIn");
    document.querySelectorAll("[data-text]").forEach(el => el.textContent = t(el.dataset.text));
    for (const id of ["language", "logout"]) {
        const button = byId(id);
        button.title = t(id);
        button.setAttribute("aria-label", t(id));
    }
    byId("language").lang = chinese ? "en" : "zh-Hans";
    byId("login").hidden = !!token;
    byId("dashboard").hidden = byId("logout").hidden = !token;
    byId("login-error").textContent = !secure ? t("insecure") : !token && error ? t(error) : "";
    byId("error").textContent = token && error ? t(error) : "";
    byId("notice").textContent = notice ? t(notice) : "";
    byId("notice").classList.toggle("success", !pending);
    byId("change-password").disabled = !profile;
    byId("details").hidden = !profile;
    byId("password-username").value = profile?.username ?? "";
    if (profile) {
        byId("name").textContent = profile.username;
        byId("avatar").textContent = profile.username[0].toUpperCase();
        byId("created").textContent = t("created").replace("{date}", date(profile.created_at));
        renderSessions();
        renderHistory();
    }
    for (const el of credentials.elements) el.disabled = !secure || !!pending;
    for (const el of form.elements) el.disabled = !!pending;
    byId("language").disabled = byId("logout").disabled = !!pending;
    byId("dashboard").inert = !!pending;
    byId("dashboard").setAttribute("aria-busy", !!pending);
    if (pending) {
        byId("submit").querySelector("span").textContent = t("loading");
        byId("save").textContent = t("saving");
    }
}

function closeEditor() {
    form.reset();
    byId("form-error").textContent = "";
    editor.close();
}

function clearSession(reason) {
    clearTimeout(expiryTimer);
    pending?.abort();
    pending = profile = notice = undefined;
    token = "";
    expanded = false;
    error = reason;
    credentials.reset();
    closeEditor();
    confirmation.close();
    byId("confirm").onclick = null;
    for (const id of ["name", "avatar", "created", "sessions", "count", "events", "consequence", "more"]) {
        byId(id).replaceChildren();
    }
    render();
    byId("username").focus();
}

// Relative URLs keep the server's path prefix behind a reverse proxy.
async function api(path, signal, body, keepalive = false) {
    const headers = { "X-Dayplify-Platform": "web" };
    if (token) headers.Authorization = "Bearer " + token;
    if (body) headers["Content-Type"] = "application/json";
    const response = await fetch("../v1/" + path, {
        method: path === "me" ? "GET" : "POST",
        headers, signal, body: JSON.stringify(body), keepalive,
        credentials: "omit", cache: "no-store", redirect: "error"
    });
    if (!response.ok) throw response.status;
    if (path === "me" || path === "me/login") return response.json();
}

async function request(path, body, success) {
    if (!secure || pending) return;
    const signingIn = path === "me/login";
    const controller = pending = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 20000);
    error = undefined;
    notice = signingIn ? undefined : success ? "saving" : "reading";
    render();
    let reading = path === "me";
    try {
        if (!reading) {
            const result = await api(path, controller.signal, body);
            if (pending !== controller) return;
            if (path === "logout") return clearSession();
            if (signingIn) {
                token = result.token;
                credentials.reset();
                expiryTimer = setTimeout(() => clearSession("expired"), 30 * 60 * 1000);
            }
            if (editor.open) closeEditor();
            reading = true;
        }
        const latest = await api("me", controller.signal);
        if (pending !== controller) return;
        profile = latest;
        notice = success;
    } catch (status) {
        if (pending !== controller) return;
        if (path === "logout") return clearSession(status === 401 ? undefined : "logoutFailed");
        if (status === 401 && token) return clearSession("expired");
        notice = undefined;
        if (!token) {
            error = { 400: "unauthorized", 401: "unauthorized", 404: "unavailable", 429: "busy" }[status] ??
                (typeof status === "number" ? "signInError" : "failed");
        } else if (editor.open && [400, 403, 422, 429].includes(status)) {
            byId("form-error").textContent = t(status === 429 ? "busy" : status === 403 ? "wrongPassword" : "rule");
        } else {
            if (editor.open) closeEditor();
            // Do not leave old controls enabled after an ambiguous server response.
            profile = undefined;
            error = status === 429 ? "busy" : reading ? "refreshFailed" : status === 404 ? "missing" : "stale";
            if (reading) notice = success;
        }
    } finally {
        clearTimeout(timeout);
        if (pending === controller) {
            pending = undefined;
            render();
            if (!token) byId("password").focus();
            else if (editor.open) byId("current-password").focus();
            else if (signingIn || success) byId("heading").focus();
            else byId("refresh").focus({ preventScroll: true });
        }
    }
}

function confirmSignOut(session) {
    const action = session ? "revoke" : "others";
    const path = session ? "me/sessions/" + encodeURIComponent(session.id) + "/revoke" : "me/sessions/revoke-others";
    byId("question").textContent = t(action + "Title");
    byId("consequence").textContent = session ?
        t("revokeHint").replace("{device}", platform(session.platform) + " " + shortId(session)) : t("othersHint");
    byId("confirm").textContent = t(action);
    byId("confirm").onclick = () => {
        confirmation.close();
        request(path, undefined, session ? "revoke_session" : "revoke_others");
    };
    confirmation.showModal();
}

function validPassword(value) {
    const length = [...value].length;
    return length >= 8 && length <= 128;
}

credentials.onsubmit = event => {
    event.preventDefault();
    if (!secure || pending) return;
    const username = byId("username").value.trim();
    const password = byId("password").value;
    byId("password").value = "";
    if (!/^[A-Za-z0-9_.-]{3,32}$/.test(username) || !validPassword(password)) {
        error = "unauthorized";
        render();
        byId(username ? "password" : "username").focus();
        return;
    }
    request("me/login", { username, password });
};

form.onsubmit = event => {
    event.preventDefault();
    if (!secure || pending) return;
    const current = byId("current-password");
    const next = byId("new-password");
    const repeat = byId("repeat");
    const invalid = (field, key) => {
        byId("form-error").textContent = t(key);
        field.focus();
    };
    if (!validPassword(current.value)) return invalid(current, "wrongPassword");
    if (!validPassword(next.value)) return invalid(next, "rule");
    if (next.value === current.value) return invalid(next, "same");
    if (next.value !== repeat.value) return invalid(repeat, "mismatch");
    const body = { current_password: current.value, new_password: next.value };
    form.reset();
    byId("form-error").textContent = "";
    request("me/password", body, "change_password");
};

byId("language").onclick = () => {
    chinese = !chinese;
    render();
};
byId("logout").onclick = () => request("logout");
byId("refresh").onclick = () => request("me");
byId("change-password").onclick = () => editor.showModal();
byId("dismiss").onclick = closeEditor;
editor.oncancel = event => {
    event.preventDefault();
    if (!pending) closeEditor();
};
byId("revoke-others").onclick = () => confirmSignOut();
byId("cancel").onclick = () => confirmation.close();
confirmation.onclose = () => { byId("confirm").onclick = null; };
byId("more").onclick = () => {
    expanded = !expanded;
    renderHistory();
    byId("history").scrollIntoView({ block: "start" });
};
window.addEventListener("pagehide", () => {
    // Best effort on navigation. The explicit sign-out button waits for confirmation.
    if (token) api("logout", undefined, undefined, true).catch(() => {});
    clearSession();
});
document.querySelectorAll(".hostname").forEach(el => el.textContent = location.host);
render();
