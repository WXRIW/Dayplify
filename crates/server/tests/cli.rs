use anyhow::Result;
use std::process::Command;

#[test]
fn serve_rejects_invalid_configuration_without_printing_secrets() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let cli = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_dayplify-server"));
        command
            .env("DAYPLIFY_LANG", "en")
            .env_remove("DAYPLIFY_ADMIN_TOKEN")
            .env_remove("DAYPLIFY_ADMIN_TOKEN_FILE")
            .env_remove("DAYPLIFY_METRICS_TOKEN")
            .env_remove("DAYPLIFY_MAX_ACCOUNTS")
            .env_remove("DAYPLIFY_PASSWORD_WORKERS")
            .env_remove("DAYPLIFY_TRANSFER_WORKERS")
            .env_remove("DAYPLIFY_BIND")
            .arg("serve")
            .arg(dir.path());
        command
    };
    let secret = "invalid-test-secret";
    let token_file = dir.path().join("admin-token");
    std::fs::write(&token_file, format!("{secret}\r\n"))?;
    for (command, expected) in [
        (cli().env("DAYPLIFY_BIND", "localhost:123"), "IP address"),
        (cli().env("DAYPLIFY_ADMIN_TOKEN", secret), "32–256"),
        (
            cli().env("DAYPLIFY_ADMIN_TOKEN_FILE", &token_file),
            "32–256",
        ),
        (
            cli()
                .env("DAYPLIFY_ADMIN_TOKEN_FILE", &token_file)
                .env("DAYPLIFY_ADMIN_TOKEN", secret),
            "not both",
        ),
    ] {
        let output = command.output()?;
        assert!(!output.status.success());
        let diagnostic = String::from_utf8(output.stderr)?;
        assert!(diagnostic.contains(expected), "{diagnostic}");
        assert!(!diagnostic.contains(secret) && output.stdout.is_empty());
    }
    for (language, zh) in [("en", false), ("zh-Hans", true)] {
        for name in [
            "DAYPLIFY_METRICS_TOKEN",
            "DAYPLIFY_MAX_ACCOUNTS",
            "DAYPLIFY_PASSWORD_WORKERS",
            "DAYPLIFY_TRANSFER_WORKERS",
        ] {
            let output = cli()
                .env("DAYPLIFY_LANG", language)
                .env(name, secret)
                .output()?;
            assert!(!output.status.success() && output.stdout.is_empty());
            let expected = if zh {
                format!("错误：{name} 的值无效。")
            } else {
                format!("Error: Invalid value for {name}.")
            };
            assert_eq!(String::from_utf8(output.stderr)?.trim(), expected);
        }
        for (command, en, chinese) in [
            (cli().arg("65536"), "The port must be", "端口必须为"),
            (
                cli().env("DAYPLIFY_MAX_ACCOUNTS", "0"),
                "must be positive",
                "必须大于 0",
            ),
            (
                cli().env("DAYPLIFY_PASSWORD_WORKERS", "65"),
                "must be 1–64",
                "必须为 1 至 64",
            ),
            (
                cli().env("DAYPLIFY_TRANSFER_WORKERS", "257"),
                "must be 1–256",
                "必须为 1 至 256",
            ),
            (
                cli()
                    .env("DAYPLIFY_METRICS_TOKEN", secret)
                    .env("DAYPLIFY_ADMIN_TOKEN", secret),
                "different admin and metrics tokens",
                "管理员令牌和监控令牌不能相同",
            ),
        ] {
            let output = command.env("DAYPLIFY_LANG", language).output()?;
            assert!(!output.status.success() && output.stdout.is_empty());
            let diagnostic = String::from_utf8(output.stderr)?;
            assert!(
                diagnostic.contains(if zh { chinese } else { en }),
                "{diagnostic}"
            );
            assert!(!diagnostic.contains(secret));
        }
    }
    Ok(())
}

#[test]
fn cli_lists_only_commands_supported_on_this_platform() -> Result<()> {
    for (language, title) in [("en", "Dayplify Sync"), ("zh-Hans", "Dayplify 同步服务")] {
        let mut cli = Command::new(env!("CARGO_BIN_EXE_dayplify-server"));
        cli.env("DAYPLIFY_LANG", language);
        let output = cli.output()?;
        assert!(output.status.success());
        let help = String::from_utf8(output.stdout)?;
        assert!(help.starts_with(title));
        assert!(help.contains("/account/"));
        assert!(help.contains(if language == "en" {
            "Sign-in history and security"
        } else {
            "登录记录与安全"
        }));
        for name in ["init", "registration", "serve", "backup", "restore"] {
            assert!(help.contains(&format!("dayplify-server {name} ")));
        }
        assert_eq!(help.contains("dayplify-server service "), cfg!(windows));

        let invalid = cli.args(["unknown", "."]).output()?;
        assert!(!invalid.status.success());
        let diagnostic = String::from_utf8(invalid.stderr)?;
        assert!(diagnostic.contains("registration"));
        assert_eq!(diagnostic.contains("service"), cfg!(windows));
    }
    Ok(())
}
