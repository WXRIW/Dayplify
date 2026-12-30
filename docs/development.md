# Dayplify 开发指南

[Read in English](development.en.md)

Dayplify 的原生客户端共用 Rust 核心。Windows 使用 WinUI 3，Android 使用 Jetpack Compose，iOS、iPadOS 和 macOS 使用 SwiftUI。网页端随同步服务一起构建。

仅修改文档或翻译时，在仓库根目录用 PowerShell 7 运行 `pwsh -NoProfile -File scripts/test-structure.ps1` 即可，无需安装客户端 SDK。

## 工程入口

| 组件 | 工程与源码 | 相关测试 |
| --- | --- | --- |
| [共享核心](../crates/core) | 原生客户端通过 [C 接口](../crates/core/include/DayplifyCore.h) 访问 Rust 核心。 | [存储、离线编辑和迁移测试](../crates/core/tests) |
| [同步服务](../crates/server) | [命令行和 Windows 服务](../crates/server/src/bin/dayplify-server)负责启动，HTTP 请求由 [API 路由](../crates/server/src/api)处理。 | [服务端集成测试](../crates/server/tests) |
| [网页端](../crates/server/web) | 分别维护[任务页](../crates/server/web/tasks)、[个人中心](../crates/server/web/account)和根目录的管理页。 | [网页检查与本机试用](#网页端) |
| [Windows](#windows) | 用 Visual Studio 打开 [Dayplify.sln](../apps/windows/Dayplify.sln)。读取 Microsoft To Do 的逻辑在 [Graph 类库](../apps/windows/Dayplify.Graph)。 | [模拟导入测试](../apps/windows/Dayplify.Graph.Tests) |
| [Android](#android) | 用 Android Studio 打开 [apps/android](../apps/android)。 | [应用与测试源码](../apps/android/app/src) |
| [iOS 与 macOS](#ios-与-macos) | 用 Xcode 打开 [Dayplify.xcodeproj](../apps/apple/Dayplify.xcodeproj)，查看[主应用](../apps/apple/Sources)和[扩展](../apps/apple/Extensions)。 | [Apple 测试目标](../apps/apple/Tests) |

有两类文件会影响多个平台。[中英文导入样例](../samples)共用 ID，[迁移测试](../crates/core/tests/migration.rs)依靠它们核对重复导入与本地编辑。Windows、Apple 和网页端共用[应用标志](../assets/branding/Mark.svg)。

## 从源码构建

以下命令都从仓库根目录开始。Cargo 默认写入 `target/`，[打包脚本](../scripts)将预览包和检查报告放入 `artifacts/`。这两个目录都由 Git 忽略。

### Rust 核心与同步服务

准备 Rust 和本机 C 编译工具链即可。Debian 或 Ubuntu 需要安装 `build-essential`、`pkg-config` 和 `libssl-dev`。

```sh
cargo build --locked --workspace
cargo test --locked --workspace
```

两个包共用 [Cargo 工作区](../Cargo.toml)和 [Cargo.lock](../Cargo.lock)。`--locked` 会在依赖解析需要改动锁文件时停止构建。更新依赖时，请把相应的锁文件改动一起提交。

集成测试在本机回环地址启动临时服务。要保留账号和任务，请按[部署指南](server.md)另建服务端数据目录。

### 网页端

网页文件会编译进 `dayplify-server`。修改 HTML、CSS 或 JavaScript 后，请重新构建并启动服务。添加静态文件时还要核对[服务端路由](../crates/server/src/api)和 [Docker 构建清单](../.dockerignore)。

用 Node.js 运行 `node --test scripts/test-web.mjs` 可检查断线重试、草稿和列表刷新。要同时验证服务端响应与权限，运行 `cargo test --locked -p dayplify-server --test web --test personal --test admin`。

手动试用时，请用独立目录启动测试实例，创建虚构账号。`/web/` 和 `/account/` 使用普通账号，`/admin/` 使用单独的管理令牌。详见[登录入口](server.md#选对登录入口)。

### Windows

准备与本机匹配的 Rust MSVC 工具链、MSVC C++ 生成工具、Windows SDK、.NET 10 SDK 和 WinUI 3 工具。确保 Visual Studio 能从 `PATH` 找到 `cargo`。选择 ARM64 或 x64，把 `Dayplify` 设为启动项目后按 F5。解决方案会编译并复制原生库。

也可以在 PowerShell 中构建。x64 电脑请将第一行的 `ARM64` 改为 `x64`。第二行用模拟响应验证 Microsoft To Do 导入。

```powershell
dotnet build .\apps\windows\Dayplify.sln -c Debug -p:Platform=ARM64
dotnet run --project .\apps\windows\Dayplify.Graph.Tests
```

运行 `.\scripts\build-windows.ps1 -Test -Zip`，脚本会检查双语资源、Graph 导入和 Rust 工作区，再按 Rust 主机架构打包客户端与服务端。首次构建或切换架构时先还原依赖，之后可加 `-Offline`。在 `artifacts\release-<时间戳>\` 找到 ZIP 后，请[检查包内文档](#检查-windows-包内文档)。界面和导入代码见 [Windows 工程说明](../apps/windows/README.md)。

### Android

在 Windows 上安装 PowerShell 7、Rust MSVC、JDK 21、Android SDK Platform 37.1、Build Tools 36.0.0 和 NDK r28c。设置 `JAVA_HOME`，或将 JDK 的 `bin` 加入 `PATH`。用 `ANDROID_HOME` 和 `ANDROID_NDK_HOME` 分别指定 SDK 和 NDK 的根目录。

```powershell
rustup target add aarch64-linux-android
.\scripts\build-android.ps1 -Test
```

`-Test` 运行本地单元测试和 Lint，生成的调试包是 `artifacts\Dayplify-android-arm64.apk`。x86_64 模拟器还需运行 `rustup target add x86_64-linux-android`，并给构建脚本加 `-Universal`。

`-DeviceTests` 只编译测试包。要在设备上验证任务提交和附件处理，请按[设备测试](../apps/android/README.md#设备测试)运行 Gradle 命令。路径和 JNI 构建过程见 [Android 工程说明](../apps/android/README.md)。

### iOS 与 macOS

在 Apple Silicon Mac 上安装完整 Xcode 和 Rust。第一次打开工程前，或修改 Rust 核心后，先生成 XCFramework。

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim
bash apps/apple/build-core.sh
open apps/apple/Dayplify.xcodeproj
```

在 Xcode 中选择 `Dayplify-iOS` 或 `Dayplify-macOS` 运行或测试。仓库已经包含生成的工程。新增或移动源文件、调整目标或修改 [project.yml](../apps/apple/project.yml) 后，在 `apps/apple` 中运行 `xcodegen generate`，将生成的工程一起提交。

`bash apps/apple/package-preview.sh` 生成 Mac 预览 DMG 和 iOS 模拟器 ZIP。Mac 包尚未公证。iOS 真机需要自己的签名团队和 App Group，参见 [Apple 工程说明](../apps/apple/README.md)。要验证账号隔离、双向同步和附件下载，请按[账号功能测试](../apps/apple/README.md#账号功能测试)启动一次性服务。

### 检查 Windows 包内文档

[打包脚本](../scripts/build-windows.ps1)会删去两份首页里 `<!-- source-only -->` 与 `<!-- /source-only -->` 之间的部分。指向源码或开发文档的链接应放在标记内，结束标记后留一空行。打包时，脚本将首页的应用图标复制到 `Assets/Dayplify.png`，并改写两份首页的图标路径。移动图标、使用指南、示例或截图时，请同步更新脚本。

运行 `.\scripts\build-windows.ps1 -Zip` 后，解压到空目录。从中英文首页分别打开使用、导入和部署指南。切换语言、跳转章节、查看图片和打开示例时，都应只用到解压出来的文件。

## 本地检查与 CI

向 `main` 推送、提交拉取请求或手动启动工作流时，[GitHub Actions](../.github/workflows/ci.yml) 在 Ubuntu 24.04 上执行两组任务。`checks` 验证仓库、网页、Rust 代码和 Graph 导入。`docker` 在独立数据卷中验证部署和恢复。原生客户端的构建、界面交互和真机行为仍需在对应平台检查。

| 检查项目 | 本地运行方式 |
| --- | --- |
| 文件排除、文档链接、工程引用、网页资源、图标和翻译 | `pwsh -NoProfile -File scripts/test-structure.ps1` |
| [双语界面用语](terminology.md) | `pwsh -NoProfile -File scripts/test-localization.ps1`。结构检查也会执行这一步。 |
| 网页脚本和交互 | 对每个脚本运行 `node --check`，再用 `node --test scripts/test-web.mjs` 检查跨午夜重试、刷新时保留草稿、解锁账号、搜索和分页。 |
| Rust 格式与警告 | 用 CI 的 Rust 1.100.1 运行 `cargo fmt --all -- --check` 和 `cargo clippy --locked --workspace --all-targets -- -D warnings`。 |
| 共享核心与同步服务 | `cargo test --locked --workspace`。只检查迁移时可用 `cargo test --locked -p dayplify-core --test migration`。 |
| Windows Graph 类库 | 安装 .NET 10 SDK 后运行 `dotnet run --project apps/windows/Dayplify.Graph.Tests -c Release`。无需真实账号。 |
| Docker | 在装有 Docker、Compose v2、curl 7.82+ 和 OpenSSL 的 Linux 主机运行 `bash scripts/test-docker.sh`。脚本使用随机端口，测试启动、管理、重建容器后的数据保留和备份恢复，最后清理测试项目。 |

准备提交时，请按[贡献指南](CONTRIBUTING.md)检查文件范围。面向用户的操作说明收录在[文档目录](README.md)，预览版本和支持平台见[项目首页](../README.md)。
