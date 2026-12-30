# 参与 Dayplify 开发

[Read in English](#contributing-to-dayplify)

安装、使用和部署说明见[文档目录](README.md)。涉及账号或私人数据泄露的问题请按[安全报告说明](SECURITY.md)私下联系维护者。

## 反馈问题

请注明操作系统、客户端和服务端版本，按顺序列出复现步骤、预期结果和实际结果。尽量使用空白测试环境复现。

- 找不到任务时，请写明原来和现在打开的空间与列表，以及是否切换过账号、删除或恢复过项目。
- 同步异常时，请按设备列出离线期间做过的修改、重新联网的顺序和每台设备最后显示的同步状态。
- 导入失败时，请说明登录导入还是文件导入、是否勾选附件，以及哪一步出错。可以先用[示例文件](../samples/graph-todo.json)试一次，逐步删去无关内容，看看问题出在读取、预览还是确认保存时。

请使用临时账号和虚构数据。分享截图和日志前，遮住用户名、服务器地址、任务内容和文件路径。真实数据库、附件、备份、Microsoft To Do 导出、`.env`、密钥和令牌都应留在本机。

## 提交修改

按平台查看[构建步骤](development.md#从源码构建)，再选择与改动有关的[本地检查](development.md#本地检查与-ci)。在拉取请求中写明改动解决的问题、影响的平台、验证方法和还没测过的环境。

| 改动 | 提交前请确认 |
| --- | --- |
| 界面文字 | 核对[分隔符和标签](terminology.md#分隔符和标签)，同步修改中英文资源，把共用表达写进术语表。运行 `pwsh -NoProfile -File scripts/test-localization.ps1`。 |
| 资料库或同步格式 | 旧资料库可以重新打开。检查过离线修改、重试和不同版本客户端之间的同步。 |
| 测试 | 保留能稳定复现问题的用例和虚构样例。本地构建产物、录屏、临时资料和测试报告放到 `artifacts/`。 |
| 依赖 | 保留第三方版权和许可声明，检查锁文件是否随依赖更新。 |

运行 `git diff --cached --stat` 检查文件范围，用 `git diff --cached --check` 找出空白字符问题。提交前再读一次实际差异，确认没有夹带本地配置或私人数据。

Android 工程附带的 Gradle Wrapper 使用 Apache-2.0。启动脚本含版权声明，[Wrapper JAR](../apps/android/gradle/wrapper/gradle-wrapper.jar) 的 `META-INF/LICENSE` 内有许可全文。

## Contributing to Dayplify

Start with the [documentation](README.md) for help using the app. If a problem could expose an account or private data, follow the [private reporting instructions](SECURITY.md#reporting-a-security-issue).

### Report a bug

Give the operating system, client and server versions. Describe the steps in order, starting from a clean setup where possible. Finish with what you expected and what happened instead.

- For a missing task, identify the workspace and list before and after the change. Mention any account switch, deletion or restore.
- For sync issues, list the offline edits on each device, the order in which devices reconnected and the last sync status each one showed.
- For import problems, say whether you signed in or opened a file, whether you included attachments and where the import failed. Try reducing the [sample file](../samples/graph-todo.en.json) to a case that fails during reading, preview or confirmation.

Use disposable accounts and synthetic data. Redact usernames, server addresses, task text and file paths from screenshots and logs. Keep real databases, attachments, backups, Microsoft To Do exports, `.env` files, keys and tokens out of reports and commits.

### Submit a change

Find the component in the [project layout](development.en.md#project-layout), follow the [build instructions](development.en.md#build-from-source) and choose the relevant [local checks](development.en.md#local-checks-and-ci). In your pull request, explain the problem, affected platforms, what you verified and which environments you couldn’t test.

| Change | Before submitting |
| --- | --- |
| UI text | Follow the [copy and tag guidelines](terminology.md#editing-ui-text), update both languages and add shared wording to the glossary. Run `pwsh -NoProfile -File scripts/test-localization.ps1`. |
| Storage or sync formats | Reopen an older database. Check offline edits, retries and sync between different client versions. |
| Tests | Include repeatable cases and synthetic examples. Keep local builds, recordings, temporary data and reports under `artifacts/`. |
| Dependencies | Check the lockfile and preserve third-party copyright and license notices. |

Run `git diff --cached --stat` to review the file list and `git diff --cached --check` to catch whitespace problems. Read the staged diff for local settings and private data before committing.

The Android Gradle Wrapper uses Apache-2.0. The launchers include copyright notices. The full license is in `META-INF/LICENSE` inside the [wrapper JAR](../apps/android/gradle/wrapper/gradle-wrapper.jar).
