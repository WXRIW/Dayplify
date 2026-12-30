use std::{borrow::Cow, env};

// Keep the help text and the unknown-command diagnostic in sync.
const COMMANDS: &[(&str, &str, &str)] = &[
    ("init", "<数据目录>", "<data-directory>"),
    (
        "registration",
        "<数据目录> [open|closed|status]",
        "<data-directory> [open|closed|status]",
    ),
    ("serve", "<数据目录> [端口]", "<data-directory> [port]"),
    #[cfg(windows)]
    (
        "service",
        "<数据目录绝对路径> [端口]",
        "<absolute-data-directory> [port]",
    ),
    (
        "backup",
        "<数据目录> <新快照目录>",
        "<data-directory> <new-snapshot-directory>",
    ),
    (
        "restore",
        "<快照目录> <新数据目录>",
        "<snapshot-directory> <new-data-directory>",
    ),
];

pub fn print_help(zh: bool) {
    println!(
        "{}",
        if zh {
            "Dayplify 同步服务"
        } else {
            "Dayplify Sync"
        }
    );
    for &(name, chinese, english) in COMMANDS {
        println!(
            "  dayplify-server {name} {}",
            if zh { chinese } else { english }
        );
    }
    println!(
        "{}",
        if zh {
            "DAYPLIFY_BIND 指定监听 IP（默认 127.0.0.1）。“登录记录与安全”位于 /account/。设置 DAYPLIFY_ADMIN_TOKEN 或 DAYPLIFY_ADMIN_TOKEN_FILE 可启用 /admin/。用独立的 DAYPLIFY_METRICS_TOKEN 启用 /metrics。"
        } else {
            "DAYPLIFY_BIND sets the listening IP (default 127.0.0.1). Open /account/ for Sign-in history and security. Set DAYPLIFY_ADMIN_TOKEN or DAYPLIFY_ADMIN_TOKEN_FILE to enable /admin/. Set a separate DAYPLIFY_METRICS_TOKEN for /metrics."
        }
    );
}

pub fn available_commands(zh: bool) -> String {
    let names: Vec<_> = COMMANDS.iter().map(|&(name, _, _)| name).collect();
    if zh {
        format!("可用命令：{}", names.join("、"))
    } else {
        format!("Available commands: {}", names.join(", "))
    }
}

pub fn chinese() -> bool {
    if let Ok(lang) = env::var("DAYPLIFY_LANG") {
        return lang.to_ascii_lowercase().starts_with("zh");
    }
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        // The low ten bits of a LANGID contain the primary language.
        (unsafe { GetUserDefaultUILanguage() } & 0x03ff) == 4
    }
    #[cfg(not(windows))]
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|key| env::var(key).ok().filter(|v| !v.is_empty()))
        .is_some_and(|v| v.starts_with("zh"))
}

pub fn english(message: &str) -> Cow<'_, str> {
    if let Some(name) = message.strip_suffix(" 的值无效。")
        && name.starts_with("DAYPLIFY_")
    {
        return Cow::Owned(format!("Invalid value for {name}."));
    }
    Cow::Borrowed(match message {
        "服务已启动" => "The service is already running.",
        "需要指定数据目录" => "Specify a data directory.",
        "需要指定一个新的目标目录" => "Specify a new destination directory.",
        "参数错误" => "Invalid arguments.",
        "端口必须为 1 至 65535。" => "The port must be between 1 and 65535.",
        "DAYPLIFY_BIND 必须是 IP 地址" => "DAYPLIFY_BIND must be an IP address.",
        "DAYPLIFY_PASSWORD_WORKERS 的值必须为 1 至 64。" => {
            "DAYPLIFY_PASSWORD_WORKERS must be 1–64."
        }
        "DAYPLIFY_TRANSFER_WORKERS 的值必须为 1 至 256。" => {
            "DAYPLIFY_TRANSFER_WORKERS must be 1–256."
        }
        "DAYPLIFY_MAX_ACCOUNTS 的值必须大于 0。" => {
            "DAYPLIFY_MAX_ACCOUNTS must be positive."
        }
        "管理员令牌和监控令牌不能相同。" => {
            "Use different admin and metrics tokens."
        }
        "管理令牌编码无效" => "Invalid administrator token encoding.",
        "管理令牌必须为 32 至 256 位英文字母、数字或 ._~-" => {
            "The administrator token must contain 32–256 ASCII letters, digits or ._~- characters."
        }
        "请只设置 DAYPLIFY_ADMIN_TOKEN 或 DAYPLIFY_ADMIN_TOKEN_FILE 其中一项" => {
            "Set either DAYPLIFY_ADMIN_TOKEN or DAYPLIFY_ADMIN_TOKEN_FILE, not both."
        }
        "无法读取 DAYPLIFY_ADMIN_TOKEN_FILE" => "Could not read DAYPLIFY_ADMIN_TOKEN_FILE.",
        "Windows 服务需要绝对路径" => "The Windows service requires an absolute path.",
        "数据目录正在被另一实例占用" => {
            "Another instance is using this data directory."
        }
        "已有数据库，请使用现有的配置" => {
            "A database already exists. Use the existing configuration."
        }
        "未找到服务端数据库，请先运行 init 并指定正确的数据目录" => {
            "No server database found. Run init first and check the data directory."
        }
        "这不是已初始化的服务端目录" => {
            "This directory has not been initialized for the server."
        }
        "仅支持普通文件" => "Only regular files are supported.",
        "目标目录已存在，请指定新路径" => {
            "The destination already exists. Choose a new directory."
        }
        "无效的目标位置" => "Invalid destination.",
        "数据库完整性检查未通过" => "Database integrity check failed.",
        "源目录不是已初始化的同步服务器" => {
            "The source is not an initialized sync server."
        }
        "服务端配置无效" => "Invalid server configuration.",
        "请先使用 restore 将备份快照恢复到新目录" => {
            "Use restore to recover this snapshot into a new directory first."
        }
        "快照缺少附件原件" => "The snapshot is missing an attachment.",
        "无效的附件文件" => "Invalid attachment file.",
        "备份附件校验失败" => "Backup attachment verification failed.",
        "无效的备份路径" => "Invalid backup path.",
        "不支持的备份版本" => "Unsupported backup version.",
        "备份数据库校验失败" => "Backup database verification failed.",
        "备份清单不符" => "The backup manifest does not match the files.",
        _ => return dayplify_core::language::english(message),
    })
}
