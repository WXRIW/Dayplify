# Apple 客户端

iOS、iPadOS 和 macOS 客户端共用 SwiftUI 任务界面和 Rust 核心，最低支持 iOS 16.0、iPadOS 16.0 和 macOS 13.0。Mac 预览包支持 arm64 和 x86_64，iOS 模拟器包适用于 Apple Silicon Mac。

预览包的安装方式见[中文说明](../../docs/guide.md#iphoneipad-和-mac)或[英文说明](../../docs/guide.en.md#iphone-ipad-and-mac)。

## 从源码构建

在 Apple Silicon Mac 上安装完整 Xcode 和稳定版 Rust。从仓库根目录运行以下命令。初次编译和共享核心变更后，都要先运行 `build-core.sh`。

~~~bash
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
export PATH="$HOME/.cargo/bin:$PATH"
rustup target add aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim
bash apps/apple/build-core.sh
open apps/apple/Dayplify.xcodeproj
~~~

脚本会编译 `dayplify-core`，将 Mac 的两个架构合并，再把 Mac、iOS 真机、模拟器的静态库和 [C 头文件](../../crates/core/include)打包为 `Generated/DayplifyCore.xcframework`。Swift 和 Windows 使用相同的 UTF-8 JSON 接口。Swift 调用时将网络请求与本地操作放在不同队列。

打开 [Dayplify.xcodeproj](Dayplify.xcodeproj)，按目标平台选择 Scheme。工程已随仓库提供，日常构建无需安装 XcodeGen。

## 选择 Scheme 和运行测试

| Scheme | 使用场景 |
| --- | --- |
| `Dayplify-iOS` | 运行 iPhone 或 iPad 应用、分享扩展和小组件。测试核心、App Group、快捷指令和应用重启。 |
| `Dayplify-macOS` | 构建双架构桌面应用，检查核心、主窗口、任务详情和快速添加浮窗。 |
| `CoreTests-iOS`、`CoreTests-macOS` | 只验证 Swift 接口与真实 Rust 静态库。 |
| `Desktop-UI` | 验证鼠标和键盘操作。Mac 图形会话需要允许 Xcode 界面自动化。 |

当前 XCTest 运行库要求测试目标至少为 iOS 17 或 macOS 14。应用本身仍支持 iOS 16 和 macOS 13。测试使用独立目录。

从仓库根目录执行第一行进入工程。按需运行 Mac 或模拟器的 `test` 命令，先从 `simctl` 输出中选一个已安装的模拟器。带 `CODE_SIGNING_ALLOWED=NO` 的命令只验证真机目标能否编译。最后一行生成本机预览包。

~~~bash
cd apps/apple
xcodebuild -project Dayplify.xcodeproj -scheme Dayplify-macOS \
  -destination 'platform=macOS,arch=arm64' CODE_SIGN_IDENTITY=- test
xcrun simctl list devices available
# 将下行设备名称换成已安装的 iPhone 或 iPad 模拟器名称。
xcodebuild -project Dayplify.xcodeproj -scheme Dayplify-iOS \
  -destination 'platform=iOS Simulator,name=iPhone 18 Pro' \
  -parallel-testing-enabled NO -testLanguage zh-Hans -testRegion CN test
xcodebuild -project Dayplify.xcodeproj -scheme Dayplify-iOS \
  -configuration Release -destination 'generic/platform=iOS' CODE_SIGNING_ALLOWED=NO build
bash package-preview.sh
~~~

## 预览包与真机签名

从仓库根目录运行 `bash apps/apple/package-preview.sh` 也可以单独打包。脚本重建核心，检查应用签名、扩展、许可证和 Mac 两种架构，把文件保存在 `artifacts/apple-preview.*`，不会上传。

| 产物 | 验证方法 |
| --- | --- |
| `Dayplify-<版本>-macOS-Universal-Preview.dmg` | 在 Intel 或 Apple 芯片的 Mac 上运行。预览包使用本机临时签名，尚未公证。 |
| `Dayplify-<版本>-iOS-Simulator-arm64.zip` | 解压后把 `Dayplify.app` 拖进已启动的模拟器。 |
| `SHA256SUMS` | 在输出目录运行 `shasum -a 256 -c SHA256SUMS` 核对两个包。 |

给 iPhone 或 iPad 真机签名时，请在 Xcode 的项目设置里选择开发团队，配置 `DAYPLIFY_BUNDLE_ID` 和 `DAYPLIFY_GROUP`。默认值 `com.wxriw.Dayplify` 和 `group.com.wxriw.Dayplify` 未向 Apple 注册。主应用、分享扩展和小组件须使用同一 App Group。更换 App Group 也会更换存放本机资料库的容器。

## 工程结构

| 位置 | 在这里修改 |
| --- | --- |
| [Sources/App](Sources/App) | 任务视图、设置、导入、空间切换与账号管理 |
| [Sources/Shared](Sources/Shared) | 主应用、扩展和核心测试共用的 Rust 接口、模型、快捷操作与本地化资源 |
| [Sources/iOS](Sources/iOS) | 移动端入口与快捷指令 |
| [Sources/macOS](Sources/macOS) | Mac 入口、菜单和全局快捷键 |
| [Extensions/Share](Extensions/Share) | iOS 分享扩展 |
| [Extensions/Widget](Extensions/Widget) | “我的一天”小组件 |
| [Tests](Tests) | `Core` 和 `UI` 存放跨平台用例，`iOS` 和 `macOS` 存放依赖主应用的原生测试 |
| [Config](Config) 和 [Icons](Icons) | 目标的 Info.plist、App Group 权限和图标资源 |

新增或移动源文件、修改目标或编辑 [project.yml](project.yml) 后，在 `apps/apple` 中运行 `xcodegen generate`，一并提交配置和生成的工程。更换[共享标志](../../assets/branding/Mark.svg)后，在该目录运行 `xcrun swift make-icons.swift` 更新两套图标。

## 账号功能测试

默认的 `CoreTests` 检查本机空间和各账号的目录隔离，以及关闭后重新打开空间的行为。联机测试会注册两个临时账号，请使用一次性服务。

在仓库根目录打开第一个终端，运行以下命令。服务只监听本机回环地址。如果 `45821` 已被占用，两个终端中的端口都要换。

~~~bash
cargo build --locked -p dayplify-server
server=./target/debug/dayplify-server
data="$(mktemp -d)"
"$server" init "$data"
"$server" registration "$data" open
DAYPLIFY_BIND=127.0.0.1 "$server" serve "$data" 45821
~~~

保持服务运行。另开终端进入 `apps/apple`，执行测试。

~~~bash
TEST_RUNNER_DAYPLIFY_TEST_SERVER=http://127.0.0.1:45821 \
  xcodebuild -project Dayplify.xcodeproj -scheme CoreTests-macOS \
  -destination 'platform=macOS,arch=arm64' CODE_SIGN_IDENTITY=- \
  -only-testing:CoreTests-macOS/CoreTests/testRegisterLoginAndRevokeOnLoopback test
~~~

用例通过两份独立资料库核对任务同步、附件按需下载和备注回传。随后验证另一个账号看不到这些任务、退出后旧会话失效，以及重新登录后仍能同步。

从 Xcode 启动时，在测试环境里设置 `DAYPLIFY_TEST_SERVER`。如果没有设置，或主机不等于 `127.0.0.1`，联机用例会跳过。完成后在第一个终端按 Ctrl+C 停服。

## Microsoft To Do 导入测试

iPhone、iPad 和 Mac 使用相同的 Microsoft Entra 公共客户端。登录 Microsoft 只为读取 To Do 数据，Dayplify 的同步账号需要另外登录。

系统用 `ASWebAuthenticationSession` 打开授权页，回调为 `msauth.com.wxriw.dayplify://auth`。Rust 核心通过 PKCE 处理授权码，以 `Tasks.Read` 权限读取 Graph。授权码和令牌只用于本次导入，不写入钥匙串或资料库。更换应用注册时，请同时核对核心配置、Xcode 的 URL scheme 和 Entra 回调地址。请勿打包客户端密钥。

常规自动化测试不需要真实 Microsoft 账号。手动验证时，用测试账号和空白本机空间，依次检查取消登录、选择共享列表、跳过附件的提示和重复导入。预览期间其他窗口不能切换空间。确认前取消，资料库应保持不变。

## 原生控件优先

选中状态交给 `List`。三个平台都用独立按钮展开已完成任务，让勾选框和标题与未完成任务对齐。新建和重命名列表使用系统对话框。任务详情由 `Form`、`Picker`、`DatePicker` 和 `Toggle` 组成。

Mac 按任务列宽度、iPhone 和 iPad 按窗口尺寸类别选择详情布局。支持检查器的 iPad 和 Mac 可在侧边显示详情，紧凑窗口和较旧系统改用表单弹窗。编辑中旋转设备或改变窗口大小时保留当前编辑器。

| 系统 | 搜索与快速添加 |
| --- | --- |
| iOS 和 iPadOS 16 至 18 | 搜索框固定在导航栏下方，文字按钮和输入栏随键盘抬起。紧凑窗口使用辅助功能字号时，标题和日期分行。 |
| iOS 和 iPadOS 26 起 | 紧凑窗口把搜索收进顶部工具栏，底部用于快速添加。常规宽度在任务列顶部搜索，底部用胶囊形输入栏。表单采用系统关闭、取消和确认按钮角色。 |
| macOS 13 至 15 | 列表止于输入栏上方。侧栏底部有标准背景和分隔线，快速添加浮窗使用系统圆角输入框。 |
| macOS 26 起 | 侧栏底部使用系统滚动边缘，工具栏采用系统分组。主窗口和快速添加浮窗均使用胶囊形输入栏。 |

Mac 收起侧栏后，搜索框移到任务列的工具栏。重新展开时保留搜索词。移动端输入首条任务时，暂时隐藏空列表提示。搜索期间保留列表草稿，退出搜索或在宽屏清空搜索词后恢复。

Mac 用复选框完成任务和步骤，移动端用按钮式 `Toggle`。Mac 使用系统设置窗口和带标题栏的 `NSPanel`。任务行的完成、标题与星标，以及快速添加的输入框与日期菜单，各自保留独立操作。iOS 16 和 macOS 13 的空状态使用 `Label` 和 `Text`，新系统使用 `ContentUnavailableView`。

macOS 和 iPadOS 26 起，主窗口的胶囊形输入栏使用系统玻璃材质。开启“减少透明度”或“增强对比度”时切换为实色。有关系统行为请参阅 Apple 的[搜索栏指南](https://developer.apple.com/design/human-interface-guidelines/search-fields)和[SwiftUI 设计讲解](https://developer.apple.com/videos/play/wwdc2025/323/)。
