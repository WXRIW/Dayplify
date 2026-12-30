<p align="center">
  <img src="apps/apple/Icons/macOS.xcassets/AppIcon.appiconset/Icon-128@2x.png" width="128" height="128" alt="Dayplify 应用图标">
</p>

<h1 align="center">Dayplify</h1>

<p align="center"><a href="README.en.md">English</a></p>

Dayplify 是一款开源的跨平台待办事项应用，提供 Windows、Android、iOS、iPadOS 和 macOS 原生客户端。

无需注册，离线也能添加、编辑和完成任务。想在手机和电脑上使用同一份清单，可以[自建同步服务](#在设备间同步)。部署后也能在浏览器里管理待办。

## 主要功能

- 在“任务”里随手记下待办，做完就勾选。也可以为工作项目、购物或旅行单独建列表，再把相关列表[放进同一组](docs/guide.md#列表分组)。
- 把复杂的任务[拆成步骤](docs/guide.md#添加和完成任务)，逐项勾选。任务详情里可以写备注、添加文件，单个附件最大 25 MiB。
- [截止日期和提醒](docs/guide.md#截止日期和提醒)可以分开设置。比如周五要交的报销单，可以让 Dayplify 在周四下午提醒你。
- 用星标标出重要任务，在“计划内”查看有截止日期或提醒的待办。忘了任务在哪个列表时，可以按名称、备注或附件名[搜索](docs/guide.md#查找任务)。
- [从 Microsoft To Do 导入](#从-microsoft-to-do-导入)列表、任务和附件，确认前可以先预览。

<p align="center">
  <img src="docs/images/windows.png" width="72%" alt="Windows 上的任务列表和“整理出差发票”的步骤、提醒与附件">&nbsp;
  <img src="docs/images/android.png" width="24%" alt="Android 上的任务、星标和步骤进度">
</p>

<details>
<summary>查看 macOS、iPhone、iPad 和网页版截图</summary>

<p align="center">
  <img src="docs/images/macos.png" width="74%" alt="macOS 的列表、任务步骤和附件">&nbsp;
  <img src="docs/images/ios.png" width="21.2%" alt="iPhone 上的待办与已完成任务">
</p>

<p align="center">
  <img src="docs/images/ipados.png" width="32%" alt="iPad 上并排显示的任务列表和详情">&nbsp;
  <img src="docs/images/server-web.png" width="64%" alt="网页版的所有任务">
</p>

</details>

## 第一次使用

- [Windows](docs/guide.md#windows) 0.1.10 支持 x64 和 ARM64。安装对应架构的 .NET 10 运行时，完整解压 ZIP，运行 `Dayplify.exe`。
- [Android](docs/guide.md#android) 0.1.1 需要 Android 8.0 或更高版本。ARM64 设备可用默认 APK，x86_64 设备请用通用包。两种预览包均使用调试签名。
- [iPhone、iPad 和 Mac](docs/guide.md#iphoneipad-和-mac) 0.1.2 需要 iOS 16、iPadOS 16 或 macOS 13 及以上版本。Mac 预览包尚未公证。iOS 包用于模拟器，真机需自行签名。
- [网页版](docs/server.md#网页版任务)随同步服务提供。在服务器地址后加 `/web/`，用已有的同步账号登录。

打开客户端后，选择“任务”或新建一个列表，输入第一条待办。各平台的快捷键、保存方式和通知设置见[使用指南](docs/guide.md)。

## 在设备间同步

默认情况下，客户端把任务和附件保存在“本机空间”。**登录同步账号不会自动上传本机空间的任务。** 切回本机空间就能找到它们。

需要同步时，在各设备上填写同一个 HTTPS 地址，[登录同一账号](docs/guide.md#注册登录与切换)，再新建或导入任务。断网时可以继续编辑，联网后应用会同步改动。首次使用时可以在电脑上新建一项任务，在手机上勾选完成，[检查两边的同步状态](docs/guide.md#检查同步状态)。

自建服务可用 [Docker Compose](docs/server.md#用-docker-compose-启动)，也可直接在 [Linux](docs/server.md#linux-前台运行) 或 [Windows](docs/server.md#windows-前台运行) 上运行。自助注册默认关闭，管理员可以在[管理页创建账号](docs/server.md#管理账号与会话)。连接其他设备前，请按[部署指南](docs/server.md)配置 [HTTPS](docs/server.md#让其他设备同步)。

## 从 Microsoft To Do 导入

先切换到要接收任务的空间，再[登录 Microsoft 账号](docs/graph-import.md)。选好列表后，核对任务和附件，确认后即可导入。Dayplify 会复制所选内容，原任务仍留在 Microsoft To Do，此后的修改互不影响。

仓库附有一份[差旅示例](samples/graph-todo.json)。按[离线导入步骤](docs/graph-import.md#从本地-graph-json-文件导入)打开它，就能在本机试用导入功能，无需登录 Microsoft。

## 数据与备份

任务数据库、附件和备份均未加密。服务器快照只包含已同步的数据。升级前请分别备份[本机资料](docs/guide.md#备份与换机)和[服务器数据](docs/server.md#备份恢复与迁移)，再一并更新服务端与客户端。现阶段的功能限制见[预览版说明](docs/guide.md#当前限制)。

<!-- source-only -->
## 本地构建

[开发指南](docs/development.md)列出了 [Windows](docs/development.md#windows)、[Android](docs/development.md#android)、[iOS 和 macOS](docs/development.md#ios-与-macos) 的构建环境和运行步骤。

在仓库根目录执行 `cargo test --locked --workspace` 可测试共享核心和同步服务。要在本机试运行服务，执行 `docker compose up -d --build`，再[创建第一个账号](docs/server.md#数据卷和注册开关)。

更多说明见[文档目录](docs/README.md)和[贡献指南](docs/CONTRIBUTING.md)。涉及凭据或私人数据的问题请[私下报告](docs/SECURITY.md)。
<!-- /source-only -->

## 开源许可

Dayplify 采用 [MIT 许可证](LICENSE)。第三方组件保留各自的许可证和版权声明。
