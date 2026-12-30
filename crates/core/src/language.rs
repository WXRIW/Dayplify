//! Translate known diagnostics at the display boundary. Never run translation
//! over snapshots, user text, attachment names, or the input to an import proof.
use std::borrow::Cow;

// The original warning keys are part of the import proof. Rename them only
// for display, after preview or confirmation, without touching imported text.
pub fn import_warning(reason: String, in_english: bool) -> String {
    if in_english {
        return english(&reason).into_owned();
    }
    match reason.as_str() {
        "共享清单按个人清单导入" => "共享列表按个人列表导入".into(),
        "目标清单已删除，已跳过新任务。请先恢复清单再导入。" => {
            "目标列表已删除，已跳过新任务。请先恢复列表再导入。".into()
        }
        _ => reason,
    }
}

pub fn english(message: &str) -> Cow<'_, str> {
    let translated = match message {
        "已取消 Microsoft To Do 导入" => "Microsoft To Do import canceled.",
        "Microsoft 授权已失效或权限不足，请重新登录并允许 Tasks.Read" => {
            "Microsoft authorization expired or access was denied. Sign in again and grant Tasks.Read."
        }
        "Microsoft To Do 返回的数据不完整或格式异常，请重试" => {
            "Microsoft To Do returned incomplete or invalid data. Try again."
        }
        "Microsoft To Do 服务繁忙，请稍后重试" => {
            "Microsoft To Do is busy. Try again later."
        }
        "无法读取 Microsoft To Do 数据，请检查网络后重试" => {
            "Could not read Microsoft To Do data. Check your connection and try again."
        }
        "本次读取超过 64 MiB，请分批选择列表或取消包含附件" => {
            "The download exceeds 64 MiB. Select fewer lists or exclude attachments."
        }
        "Microsoft 登录已过期，请重新登录" => {
            "Your Microsoft session expired. Sign in again."
        }
        "无法完成 Microsoft 登录，请重试" => {
            "Could not complete Microsoft sign-in. Try again."
        }
        "Microsoft 登录回调无效，请重新登录" => {
            "Invalid Microsoft sign-in response. Sign in again."
        }
        "Microsoft To Do 导入正在进行中" => {
            "A Microsoft To Do import is already in progress."
        }
        "请重新选择要导入的列表" => "Select the lists to import again.",
        "请先预览 Microsoft To Do 数据" => "Preview the Microsoft To Do data first.",
        "服务器返回内容过大" => "The server response is too large.",
        "请填写不包含登录信息和参数的服务器地址" => {
            "Enter a server address without credentials or query parameters."
        }
        "远程服务器需要 HTTPS" => "Remote servers require HTTPS.",
        "请先登录" => "Sign in first.",
        "本次登录已失效，请重新登录。" => {
            "Your session has ended. Please sign in again."
        }
        "请输入有效的服务器地址。" => "Enter a valid server address.",
        "无法连接服务器，请检查网络后重试。" => {
            "Couldn’t connect to the server. Check your connection and try again."
        }
        "服务器未能完成请求，请稍后重试。" => {
            "The server couldn’t complete the request. Try again later."
        }
        "无法读取服务器响应，请重试。" => {
            "Couldn’t read the server response. Try again."
        }
        "请直接填写服务器的最终地址" => {
            "Enter the final server address without redirects."
        }
        "用户名应为 3 至 32 位英文字母、数字、下划线、点或连字符，密码应为 8 至 128 个字符" => {
            "Use 3–32 letters (A–Z), digits, underscores, dots or hyphens for your username and 8–128 characters for your password."
        }
        "此服务器已关闭注册" => "Registration is closed on this server.",
        "此服务器的账号数量已达上限" => "This server has reached its account limit.",
        "用户名已被使用" => "That username is already taken.",
        "用户名或密码错误" => "Incorrect username or password.",
        "请求过于频繁，请稍后再试。" => {
            "Too many requests. Please wait and try again."
        }
        "服务器返回了无效的登录信息" => "Invalid sign-in response from the server.",
        "服务器不支持此协议" => "This server does not support the sync protocol.",
        "请先更新同步服务器以支持列表分组。改动已保存在本机。" => {
            "Update your sync server to support list groups. Your changes are saved on this device."
        }
        "服务器地址与本地资料库不匹配" => {
            "The server address does not match this workspace."
        }
        "服务器标识已更改，未上传数据" => {
            "The server identity changed. No data was uploaded."
        }
        "无法打开当前资料库，请检查账号和本机数据。" => {
            "Cannot open this workspace. Check your account and local data."
        }
        "无效的附件编号" => "Invalid attachment ID.",
        "相同的操作标识包含不同数据" => {
            "Two changes with the same ID contain different data."
        }
        "无实例编号" => "Missing server instance ID.",
        "项目不存在" => "This item no longer exists.",
        "目标组不存在或已解散，请选择其他组。" => {
            "The group no longer exists. Choose another group."
        }
        "项目已删除，请先恢复再编辑。" => {
            "This item was deleted. Restore it before editing."
        }
        "目标列表不存在或已删除，请先恢复列表或选择其他列表。" => {
            "The destination list is missing or deleted. Restore it first or choose another list."
        }
        "此项在编辑时已更新。请先复制要保留的修改，重新打开后再试。" => {
            "This item changed while you were editing. Copy any edits you want to keep, reopen the item and try again."
        }
        "标题不能为空" => "Enter a title.",
        "附件校验失败" => "Attachment verification failed.",
        "本机附件缺失或损坏，请恢复原件后重试。" => {
            "The local attachment is missing or damaged. Restore the original file and try again."
        }
        "无法读取文件" => "Could not read the file.",
        "无法保存文件" => "Could not save the file.",
        "当前版本支持不超过 25 MiB 的单个附件" => {
            "Each attachment must be 25 MiB or smaller."
        }
        "无效的文件名" => "Invalid file name.",
        "此资料库已关联另一台服务器" => "This workspace is linked to another server.",
        "本机有数据，合并前需要确认" => "Confirm the merge before syncing local data.",
        "未连接" => "Not connected.",
        "同步进度不可用" => "The sync position is unavailable.",
        "同步请求与实例不匹配" => "The sync request is for a different server instance.",
        "附件尚未上传" => "The attachment has not been uploaded yet.",
        "服务器历史已回退，请先核对备份" => {
            "Server history has been rolled back. Check your backup before syncing."
        }
        "无效的同步应答" => "Invalid sync response.",
        "另一个同步已经完成，请重试" => "Another sync just finished. Try again.",
        "无效的修改时间" => "Invalid modification time.",
        "修改为空或过长" => "The change is empty or too large.",
        "无效备注" => "Invalid note.",
        "数据仍含有分页链接，请合并所有页面后再导入" => {
            "Pagination links remain. Combine all pages before importing."
        }
        "其他进度状态按未完成处理" => {
            "Other progress states were treated as incomplete."
        }
        "HTML 备注按原始文本保留" => "HTML notes were preserved as raw text.",
        "无效截止日期" => "Invalid due date.",
        "提醒缺少明确时差或使用了尚不支持的时区，已跳过" => {
            "Skipped a reminder with a missing UTC offset or unsupported time zone."
        }
        "重复规则已保存，暂不启用" => {
            "Recurrence rules were saved but are currently inactive."
        }
        "完成时间缺失或无法确定，已保留完成状态" => {
            "Completion time missing or ambiguous. Completion status was kept."
        }
        "分类已保存，暂不启用" => "Categories were saved but are currently inactive.",
        "外部链接已保存，暂不启用" => {
            "External links were saved but are currently inactive."
        }
        "开始时间已保存，暂不启用" => {
            "Start times were saved but are currently inactive."
        }
        "未提供步骤集合，无法核对步骤" => "No steps were supplied for verification.",
        "步骤缺少完成状态" => "A step has no completion status.",
        "步骤标识重复" => "Duplicate step ID.",
        "未提供附件数据，无法核对附件" => {
            "No attachments were supplied for verification."
        }
        "缺少文件内容，已跳过附件" => "Skipped an attachment with no file content.",
        "附件内容不是有效的 Base64" => "Invalid Base64 attachment data.",
        "附件超过 25 MiB，已跳过" => "Skipped an attachment larger than 25 MiB.",
        "附件大小不符" => "Attachment size mismatch.",
        "附件标识重复" => "Duplicate attachment ID.",
        "请选择普通 JSON 文件" => "Select a regular JSON file.",
        "导入文件不能超过 64 MiB" => "The import file must be 64 MiB or smaller.",
        "导入数据不能超过 64 MiB" => "The import data must be 64 MiB or smaller.",
        "导入数据必须是 JSON 对象" => "The import data must be a JSON object.",
        "无法解析导入文件" => "Could not read the import file.",
        "列表标识重复" => "Duplicate list ID.",
        "共享清单按个人清单导入" => "A shared list was imported as a personal list.",
        "目标清单已删除，已跳过新任务。请先恢复清单再导入。" => {
            "New tasks were skipped because the list was deleted. Restore it before importing again."
        }
        "任务标识重复" => "Duplicate task ID.",
        "导入数据或资料库已变化，请重新预览" => {
            "The import data or workspace changed. Preview the import again."
        }
        "无效的保存路径" => "Invalid destination path.",
        "未知操作" => "Unknown operation.",
        "请求为空" => "Empty request.",
        "核心处理失败" => "The local core could not complete the request.",
        _ => {
            for (prefix, en) in [
                ("不支持的字段或内容格式：", "Unsupported field or value: "),
                ("缺少必填字段 ", "Missing required field "),
                ("需要数组字段 ", "Expected an array for "),
                ("缺少参数 ", "Missing parameter "),
            ] {
                if let Some(name) = message.strip_prefix(prefix) {
                    return Cow::Owned(format!("{en}{name}"));
                }
            }
            message
        }
    };
    Cow::Borrowed(translated)
}
