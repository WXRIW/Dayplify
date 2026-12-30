# Dayplify 文档

初次使用 Dayplify，可以先看[使用指南](guide.md)，了解如何记下待办、整理列表和设置提醒。只在本机使用时无需注册或部署服务。各平台的截图、版本和系统要求见[项目首页](../README.md)。

Start with the [user guide](guide.en.md) to add tasks, organize lists and set reminders. You can work locally without an account or a server. See the [project home page](../README.en.md) for screenshots, preview versions and system requirements.

## 使用 Dayplify

| 简体中文 | English |
| --- | --- |
| [选择平台并安装](../README.md#第一次使用) | [Choose and install an app](../README.en.md#get-started) |
| [添加任务、拆分步骤和附加文件](guide.md#添加和完成任务) | [Add tasks, break them into steps and attach files](guide.en.md#add-and-complete-tasks) |
| [设置截止日期和提醒](guide.md#截止日期和提醒) | [Set due dates and reminders](guide.en.md#due-dates-and-reminders) |
| [搜索任务和切换视图](guide.md#查找任务) | [Search for tasks and browse views](guide.en.md#find-tasks) |
| [列表分组](guide.md#列表分组) | [Organize lists into groups](guide.en.md#list-groups) |
| [更改应用语言](guide.md#界面语言) | [Choose a language](guide.en.md#choose-a-language) |
| [登录账号或切回本机空间](guide.md#注册登录与切换) | [Sign in or switch back to the local workspace](guide.en.md#register-sign-in-and-switch-accounts) |
| [检查两台设备之间的同步](guide.md#检查同步状态) | [Check sync between devices](guide.en.md#check-sync-status) |
| [在浏览器里管理任务](server.md#网页版任务) | [Manage tasks in a browser](server.en.md#dayplify-web) |
| [查看登录记录、更改密码](server.md#登录记录与安全) | [Review sign-ins and change your password](server.en.md#sign-in-history-and-security) |
| [找回任务或恢复已删除的列表](guide.md#找回任务和列表) | [Find missing tasks or restore a deleted list](guide.en.md#find-missing-tasks-and-lists) |
| [备份本机资料或换设备](guide.md#备份与换机) | [Back up local data or switch devices](guide.en.md#backups-and-new-devices) |
| [查看预览版限制](guide.md#当前限制) | [Check preview limits](guide.en.md#preview-limits) |

## 从 Microsoft To Do 迁移

| 简体中文 | English |
| --- | --- |
| [选择接收空间和导入方式](graph-import.md) | [Choose a workspace and an import method](graph-import.en.md) |
| [用示例文件试一次离线导入](graph-import.md#从本地-graph-json-文件导入) | [Try an offline import](graph-import.en.md#import-a-local-graph-json-file) |
| [打开中文示例文件](../samples/graph-todo.json) | [Open the English sample file](../samples/graph-todo.en.json) |
| [核对能迁移的字段](graph-import.md#两种方式能迁移哪些内容) | [Check which fields transfer](graph-import.en.md#what-both-methods-import) |
| [在 Windows 上补齐附件](graph-import.md#windows-附件读取) | [Recover missing files on Windows](graph-import.en.md#attachments-on-windows) |
| [重复导入与跳过规则](graph-import.md#确认前后) | [Find out why a repeat import skipped items](graph-import.en.md#what-happens-when-you-confirm) |

## 自建同步服务

| 简体中文 | English |
| --- | --- |
| [首次部署与账号创建](server.md) | [Set up a server and create the first account](server.en.md) |
| [选择登录地址和凭据](server.md#选对登录入口) | [Choose the right sign-in address and credentials](server.en.md#which-address-to-use) |
| [用 Docker Compose 启动](server.md#用-docker-compose-启动) | [Start with Docker Compose](server.en.md#start-with-docker-compose) |
| [在 Linux 上运行](server.md#linux-前台运行) | [Run on Linux](server.en.md#run-in-the-foreground-on-linux) |
| [在 Windows 上运行](server.md#windows-前台运行) | [Run on Windows](server.en.md#run-in-the-foreground-on-windows) |
| [启用管理页](server.md#启用-web-管理) | [Enable the admin dashboard](server.en.md#enable-web-administration) |
| [管理账号、密码与登录会话](server.md#管理账号与会话) | [Manage accounts, passwords and sessions](server.en.md#manage-accounts-and-sessions) |
| [为其他设备配置 HTTPS](server.md#让其他设备同步) | [Set up HTTPS for other devices](server.en.md#connect-other-devices) |
| [监控服务](server.md#监控服务) | [Monitor the server](server.en.md#monitor-the-service) |
| [备份、恢复或迁移服务器](server.md#备份恢复与迁移) | [Back up, restore or migrate the server](server.en.md#backup-restore-and-migration) |
| [排查连接、注册和恢复问题](server.md#常见问题) | [Troubleshoot connections, registration and recovery](server.en.md#troubleshooting) |

## 开发与维护

| 简体中文 | English |
| --- | --- |
| [了解项目结构，从源码构建](development.md) | [Explore the code and build from source](development.en.md) |
| [Windows 工程与打包](../apps/windows/README.md) | [Build for Windows](development.en.md#windows) |
| [Android 工程与设备测试](../apps/android/README.md) | [Build for Android](development.en.md#android) |
| [Apple 工程与签名](../apps/apple/README.md) | [Build for iOS and macOS](development.en.md#ios-and-macos) |
| [运行本地检查，了解 CI](development.md#本地检查与-ci) | [Run local checks and review CI coverage](development.en.md#local-checks-and-ci) |
| [配置 Microsoft 客户端 ID](graph-import.md#客户端-id-和回调地址) | [Configure the Microsoft client ID](graph-import.en.md#client-id-and-redirect-uris) |
| [查找界面用语和资源键](terminology.md) | [Look up UI terms and resource keys](terminology.md) |
| [反馈问题或提交修改](CONTRIBUTING.md) | [Report a bug or propose a change](CONTRIBUTING.md#contributing-to-dayplify) |
| [私下报告安全问题](SECURITY.md) | [Report a security issue privately](SECURITY.md#reporting-a-security-issue) |
