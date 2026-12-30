# Windows 客户端

Windows 客户端采用 C#、.NET 10 和 WinUI 3，支持 x64 和 ARM64。任务管理与同步由 Rust 核心实现，Microsoft To Do 导入使用独立的 .NET 类库。

预览包的安装方式和快捷键见[中文使用指南](../../docs/guide.md#windows)或[英文使用指南](../../docs/guide.en.md#windows)。

## 从源码构建

开发桌面应用需要 .NET 10 SDK、Windows SDK、WinUI 3 工具、MSVC C++ 生成工具和与本机架构匹配的 Rust MSVC 工具链。安装后打开新终端，确认能运行 `cargo`。Visual Studio 也需要从 `PATH` 找到它。

用 Visual Studio 打开 [Dayplify.sln](Dayplify.sln)，选择 ARM64 或 x64，将 `Dayplify` 设为启动项目，按 F5。Debug 和 Release 都会编译并复制对应的 Rust 原生库。

用 PowerShell 时，在仓库根目录执行第一行构建解决方案。x64 电脑请把 `ARM64` 换成 `x64`。第二行单独运行导入测试，只要求 .NET 10 SDK。

```powershell
dotnet build .\apps\windows\Dayplify.sln -c Debug -p:Platform=ARM64
dotnet run --project .\apps\windows\Dayplify.Graph.Tests
```

## 解决方案结构

| 功能 | 工程和文件 |
| --- | --- |
| 窗口、任务编辑和日期 | [Dayplify](Dayplify) 是 WinUI 3 启动项目，编辑和日程逻辑在 [Tasks](Dayplify/Tasks)。 |
| 账号切换和连接 | [Sync](Dayplify/Sync) 管理本机保存的账号与同步连接。 |
| Microsoft 登录和预览 | [Import](Dayplify/Import) 处理授权回调、选择列表、附件和导入确认。 |
| 读取 Microsoft Graph | [Dayplify.Graph](Dayplify.Graph) 是独立的 .NET 类库，读取列表、任务和附件。 |
| 导入回归测试 | [Dayplify.Graph.Tests](Dayplify.Graph.Tests) 是引用同一类库的控制台程序。 |

[Core.cs](Dayplify/Core.cs) 通过 C 接口调用 [Rust 核心](../../crates/core)。打包时直接使用与同步服务一起编译的原生库。应用标志来自 [assets/branding](../../assets/branding)，在应用内通过 `ms-appx:///Assets/Mark.svg` 读取。

## 验证导入流程

Graph 测试用模拟 HTTP 响应检查分页、步骤、时区、附件和错误重试。运行时无需打开 WinUI 窗口、启动同步服务或登录 Microsoft。

验证导入界面时，在空白测试空间打开[示例文件](../../samples/graph-todo.json)。关闭预览后，空间应保持空白。再次打开并确认导入，应看到 1 个列表、2 个任务、2 个步骤和 1 份附件。第三次预览时，列表和两项任务都应跳过。

登录问题先看 [MicrosoftTodo.cs](Dayplify/Import/MicrosoftTodo.cs)。配置自己的[应用程序 ID](../../docs/graph-import.md#客户端-id-和回调地址)时，只使用公开 ID。遇到附件缺失，结合 [AttachmentRecovery.cs](Dayplify/Import/AttachmentRecovery.cs) 和[导入日志](../../docs/graph-import.md#windows-导入日志)确认最后成功的一步。

## 生成预览包

在仓库根目录运行打包脚本。它根据 Rust 的主机架构选择 ARM64 或 x64，同时生成客户端和同步服务。

```powershell
.\scripts\build-windows.ps1 -Test
```

`-Test` 会先检查双语资源，运行 Graph 模拟导入、Rust 格式检查、Clippy 和工作区测试。服务端测试会在本机回环地址启动临时实例。首次构建和切换架构后需要还原依赖，缓存齐全后可加 `-Offline`。

普通输出目录为 `artifacts\Dayplify-win-arm64` 或 `artifacts\Dayplify-win-x64`。加 `-Zip` 会在 `artifacts\release-<时间戳>\` 下新建目录并压缩，避免带入上次的文件。解压后检查 `Dayplify.exe`、`dayplify-server.exe` 和[包内文档](../../docs/development.md#检查-windows-包内文档)。

## Windows 界面约定

窗口使用 [TitleBar](https://learn.microsoft.com/windows/apps/develop/ui/controls/title-bar)，侧栏和搜索使用 [NavigationView](https://learn.microsoft.com/windows/apps/develop/ui/controls/navigationview)，任务由 [ListView](https://learn.microsoft.com/windows/apps/develop/ui/controls/listview-and-gridview) 分组显示。用 XAML 数据模板排布内容，让 WinUI 处理选择、悬停、焦点与主题切换。

右上角的 `MenuFlyout` 使用[系统亚克力背景](https://learn.microsoft.com/windows/apps/design/style/acrylic)和系统回退样式。排序、背景颜色放在 `MenuFlyoutSubItem` 里。中文菜单使用微软雅黑 UI，英文菜单使用 Segoe UI Variable Text。

列表和详情共用星形 `CheckBox` 模板。星形来自系统字体，选中时只显示实心星，同时保留键盘操作、焦点和读屏状态。交互可参考[微软的星标示例](https://support.microsoft.com/en-us/todo/add-steps-importance-notes-tags-and-categories-to-your-tasks)。
