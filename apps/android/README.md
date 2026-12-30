# Android 客户端

Android 客户端采用 Kotlin、Jetpack Compose 和 Material 3，支持离线使用。当前预览版为 0.1.1，最低支持 Android 8.0（API 26），目标版本为 Android 17（API 37）。

安装与使用说明见[中文版](../../docs/guide.md#android)和[英文版](../../docs/guide.en.md#android)。

## Windows 构建

从仓库根目录运行命令。构建脚本和 Gradle 的原生库任务都需要 PowerShell 7。工程自带 Gradle Wrapper 9.9.4。

| 工具 | 路径与版本 |
| --- | --- |
| Rust MSVC | 根据设备架构安装 Android 目标，见下方命令。 |
| JDK 21 | 设置 `JAVA_HOME` 或把 JDK 的 `bin` 加入 `PATH`。脚本也会尝试查找 Visual Studio 安装的 JDK 21。 |
| Android SDK | 安装 Platform 37.1 和 Build Tools 36.0.0。`ANDROID_HOME` 指向 SDK 根目录。未设置时，先检查 `%LOCALAPPDATA%\Android\Sdk`，再检查 Visual Studio 默认目录。 |
| NDK r28c | `ANDROID_NDK_HOME` 指向 NDK 根目录。使用 SDK 管理器安装时，默认位于 `ndk\28.2.13676358`。 |

### ARM64 设备

前两行生成调试签名的 `artifacts\Dayplify-android-arm64.apk`，同时运行单元测试和 Lint。需要安装并启动应用时，再用 `adb devices` 查序列号，替换第三行的占位符。要和日常使用的应用分开安装，给第三行加 `-Isolated`。

```powershell
rustup target add aarch64-linux-android
.\scripts\build-android.ps1 -Test
.\scripts\build-android.ps1 -Device '<ADB 序列号>'
```

`-Offline` 适用于依赖已下载的环境。脚本先交叉编译共享 Rust 核心，再用 NDK 编译 JNI 接口，最后把两份原生库打入 APK。只更新原生库时，运行 `.\scripts\build-android.ps1 -NativeOnly`。直接用 Gradle 构建时，`buildDayplifyNative` 会调用 `pwsh.exe` 为每种架构做同样的工作。

### x86_64 模拟器和 Chromebook

通用包 `artifacts\Dayplify-android-universal.apk` 同时包含 ARM64 和 x86_64。用 Gradle 构建时传入 `-PdayplifyUniversal=true`。

```powershell
rustup target add aarch64-linux-android x86_64-linux-android
.\scripts\build-android.ps1 -Universal -Test -DeviceTests
```

`-DeviceTests` 只生成设备测试包。要让用例在设备上实际运行，请继续执行下一节的 Gradle 命令。

## 设备测试

先用 `adb devices` 确认测试设备已连接并授权。从仓库根目录切换到 Android 工程，然后运行隔离测试。x86_64 模拟器还需在第二行加 `-PdayplifyUniversal=true`。

```powershell
cd apps/android
.\gradlew.bat -PdayplifyIsolated=true :app:connectedQaAndroidTest
```

Gradle 会安装 `com.wxriw.dayplify.qa` 和 `com.wxriw.dayplify.qa.test`。`DayplifyTestRunner` 使用独立缓存目录，测试数据不会写入普通应用 `com.wxriw.dayplify` 的资料库。

[提交测试](app/src/androidTest/java/com/wxriw/dayplify/ActivitySubmissionTest.kt)检查界面重建后任务、步骤、列表和组会不会重复创建。[附件测试](app/src/androidTest/java/com/wxriw/dayplify/data/AttachmentTest.kt)检查文件名和读写错误。只需编译隔离测试包时，从仓库根目录运行 `.\scripts\build-android.ps1 -Isolated -DeviceTests`。隔离版的输出文件名会加上 `-qa`，例如 `artifacts\Dayplify-android-arm64-qa.apk`。

## Android 工程

用 Android Studio 打开 [apps/android](.)。[settings.gradle.kts](settings.gradle.kts) 加载 `:app` 模块。应用、Activity、广播接收器、小组件、WorkManager 和 JNI 入口位于[根包](app/src/main/java/com/wxriw/dayplify)。修改入口时对照 [AndroidManifest.xml](app/src/main/AndroidManifest.xml) 和 JNI 符号。

| 子包 | 主要职责 |
| --- | --- |
| [data](app/src/main/java/com/wxriw/dayplify/data) | 任务模型、账号凭据、资料库和 Rust 调用 |
| [microsoft](app/src/main/java/com/wxriw/dayplify/microsoft) | 浏览器授权、导入预览和确认 |
| [system](app/src/main/java/com/wxriw/dayplify/system) | 提醒、通知及小组件使用的 Intent |
| [ui](app/src/main/java/com/wxriw/dayplify/ui) | 工作区与 ViewModel。子包分别管理[任务编辑](app/src/main/java/com/wxriw/dayplify/ui/tasks)、[设置](app/src/main/java/com/wxriw/dayplify/ui/settings)、[共用控件](app/src/main/java/com/wxriw/dayplify/ui/components)和[主题](app/src/main/java/com/wxriw/dayplify/ui/theme)。 |

[单元测试](app/src/test/java/com/wxriw/dayplify)按被测包组织，[设备用例](app/src/androidTest/java/com/wxriw/dayplify)单独存放。[JNI 桥接代码](app/src/main/cpp/dayplify.c)与 Apple 客户端共用 [C 头文件](../../crates/core/include/DayplifyCore.h)，用 UTF-8 字节数组传递中文和 Emoji。

## 导入与同步

[Microsoft 登录](../../docs/graph-import.md#登录-microsoft-账号)使用授权码和 PKCE，令牌只留在本次导入的内存中。普通版和 Dayplify QA 都接收 `msauth.com.wxriw.dayplify://auth` 回调。若同时安装了两版，返回应用时选择发起登录的那一版。系统总选错时，先清除对应应用的默认打开设置。

关闭浏览器后，可以回到应用取消并重新登录。如果 Android 已回收应用进程，从设置重新发起导入。

检查[多设备同步](../../docs/guide.md#注册登录与切换)时，分别验证当前空间的前台同步和 WorkManager 后台刷新。客户端使用 rustls 和内置公共根证书。Android 17 起访问局域网服务器需要单独授权。
