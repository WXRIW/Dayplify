# Developing Dayplify

[简体中文](development.md)

The native clients share a Rust core. Windows uses WinUI 3, Android uses Jetpack Compose, and iOS, iPadOS and macOS use SwiftUI. The web app builds with the sync server.

For documentation or translation changes, run `pwsh -NoProfile -File scripts/test-structure.ps1` from the repository root with PowerShell 7. This check requires no client SDKs.

## Project layout

| Component | Projects and source files | Tests |
| --- | --- | --- |
| [Shared core](../crates/core) | Native apps call Rust through the [C interface](../crates/core/include/DayplifyCore.h). | [Storage, offline edits and migration](../crates/core/tests) |
| [Sync server](../crates/server) | The [CLI and Windows service](../crates/server/src/bin/dayplify-server) start the server. The [API routes](../crates/server/src/api) handle requests. | [Integration tests](../crates/server/tests) |
| [Web](../crates/server/web) | The [task page](../crates/server/web/tasks) and [account page](../crates/server/web/account) have their own directories. The dashboard is at the web root. | [Browser behavior and API checks](#web) |
| [Windows](#windows) | Open [Dayplify.sln](../apps/windows/Dayplify.sln) in Visual Studio. The [Graph library](../apps/windows/Dayplify.Graph) reads Microsoft To Do data. | [Mock import tests](../apps/windows/Dayplify.Graph.Tests) |
| [Android](#android) | Open [apps/android](../apps/android) in Android Studio. | [App and test sources](../apps/android/app/src) |
| [iOS and macOS](#ios-and-macos) | Open [Dayplify.xcodeproj](../apps/apple/Dayplify.xcodeproj) in Xcode to work on the [apps](../apps/apple/Sources) or [extensions](../apps/apple/Extensions). | [Apple test targets](../apps/apple/Tests) |

Two shared resources are easy to overlook. The [sample files](../samples) use identical IDs in both languages. The [migration tests](../crates/core/tests/migration.rs) rely on those IDs to check repeat imports and local edits. Windows, Apple and web clients also share the [Dayplify mark](../assets/branding/Mark.svg).

## Build from source

Start in the repository root. Cargo writes to `target/` by default. The [packaging scripts](../scripts) put previews and test reports in `artifacts/`. Git ignores both directories.

### Rust core and sync server

Install Rust and a native C toolchain. On Debian or Ubuntu, install `build-essential`, `pkg-config` and `libssl-dev`.

```sh
cargo build --locked --workspace
cargo test --locked --workspace
```

The two crates share a [Cargo workspace](../Cargo.toml) and [Cargo.lock](../Cargo.lock). Cargo stops if resolving dependencies with `--locked` would change the lockfile. Commit the updated lockfile when changing dependencies.

Integration tests start temporary servers on loopback. To keep accounts and tasks between runs, follow the [deployment guide](server.en.md) and create a separate server directory.

### Web

The server embeds HTML, CSS and JavaScript in `dayplify-server`. Rebuild and restart it to see changes. For new files, check both the [server routes](../crates/server/src/api) and the [Docker build inputs](../.dockerignore).

Run `node --test scripts/test-web.mjs` with Node.js to check retries, drafts and list refreshes. Run `cargo test --locked -p dayplify-server --test web --test personal --test admin` to check responses and permissions.

For a manual check, start a test instance in its own directory with synthetic accounts. Use a sync account for `/web/` and `/account/` and a separate admin token for `/admin/`. See [which address to use](server.en.md#which-address-to-use).

### Windows

Install the Rust MSVC toolchain for your architecture, MSVC C++ build tools, Windows SDK, .NET 10 SDK and WinUI 3 tools. Make sure Visual Studio can find `cargo` on `PATH`. Select ARM64 or x64, make `Dayplify` the startup project and press F5. The solution builds and copies the native library.

In PowerShell, replace `ARM64` with `x64` on an x64 PC. The second line checks Microsoft To Do imports with mock responses.

```powershell
dotnet build .\apps\windows\Dayplify.sln -c Debug -p:Platform=ARM64
dotnet run --project .\apps\windows\Dayplify.Graph.Tests
```

Run `.\scripts\build-windows.ps1 -Test -Zip` to check translations, Graph imports and the Rust workspace before packaging the client and server for the Rust host architecture. Let the script restore dependencies on the first build and after switching architectures. Subsequent builds can use `-Offline`.

Find the ZIP under `artifacts\release-<timestamp>\` and [check the bundled documentation](#check-the-windows-documentation-package). The [Windows project notes](../apps/windows/README.md) cover WinUI and import code in Chinese.

### Android

On Windows, install PowerShell 7, Rust MSVC, JDK 21, Android SDK Platform 37.1, Build Tools 36.0.0 and NDK r28c. Set `JAVA_HOME` or add the JDK’s `bin` to `PATH`. Point `ANDROID_HOME` and `ANDROID_NDK_HOME` at the SDK and NDK roots.

```powershell
rustup target add aarch64-linux-android
.\scripts\build-android.ps1 -Test
```

The debug APK goes to `artifacts\Dayplify-android-arm64.apk`. The `-Test` switch runs local unit tests and lint. For x86_64 emulators, run `rustup target add x86_64-linux-android` and add `-Universal` to the build command.

The `-DeviceTests` switch builds the test APK. To run it, connect an authorized device, open `apps/android` in PowerShell and run `.\gradlew.bat -PdayplifyIsolated=true :app:connectedQaAndroidTest`. Add `-PdayplifyUniversal=true` for x86_64. The Chinese [Android notes](../apps/android/README.md) cover JNI and the [device tests](../apps/android/README.md#设备测试) for task submission and attachments.

### iOS and macOS

Install full Xcode and Rust on an Apple Silicon Mac. Build the XCFramework before opening the project for the first time and whenever the Rust core changes.

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim
bash apps/apple/build-core.sh
open apps/apple/Dayplify.xcodeproj
```

Choose `Dayplify-iOS` or `Dayplify-macOS` to run or test in Xcode. The repository includes the generated project. After adding or moving sources, changing targets or editing [project.yml](../apps/apple/project.yml), run `xcodegen generate` in `apps/apple` and commit the regenerated project too.

Run `bash apps/apple/package-preview.sh` for the Mac DMG and iOS Simulator ZIP. The Mac preview is unnotarized. A physical iOS device needs your own signing team and App Group. The Chinese [Apple notes](../apps/apple/README.md) also explain how to run [account tests](../apps/apple/README.md#账号功能测试) against a disposable loopback server to check isolation, two-way sync and attachment downloads.

### Check the Windows documentation package

The [packaging script](../scripts/build-windows.ps1) removes the section between `<!-- source-only -->` and `<!-- /source-only -->` in both home pages. Keep links to source files and developer guides inside the markers. Leave a blank line after the closing marker. The script copies the app icon to `Assets/Dayplify.png` and updates both home pages to use that path. Update the script if the icon, guides, samples or screenshots move.

Run `.\scripts\build-windows.ps1 -Zip` and extract the ZIP into an empty folder. Start from each home page and open the user, import and server guides. Check the language switches, section links, images and samples using only the extracted files.

## Local checks and CI

[GitHub Actions](../.github/workflows/ci.yml) runs two jobs on Ubuntu 24.04 for pushes to `main`, pull requests and manual runs. The `checks` job covers the repository, web app, Rust code and Graph imports. The `docker` job tests deployment and recovery in an isolated volume. Check native builds, UI interactions and device behavior on the relevant platforms.

| What to check | How to run it |
| --- | --- |
| File exclusions, documentation links, project references, web assets, icons and translations | `pwsh -NoProfile -File scripts/test-structure.ps1` |
| [UI terms in both languages](terminology.md) | `pwsh -NoProfile -File scripts/test-localization.ps1`. The structure check includes this step. |
| Web scripts and behavior | Run `node --check` on each script, then `node --test scripts/test-web.mjs` for midnight retries, drafts on refresh, account unlocking, search and paging. |
| Rust formatting and warnings | Use Rust 1.100.1 to match CI. Run `cargo fmt --all -- --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings`. |
| Shared core and server | `cargo test --locked --workspace`. For migration alone, run `cargo test --locked -p dayplify-core --test migration`. |
| Windows Graph library | Run `dotnet run --project apps/windows/Dayplify.Graph.Tests -c Release` with the .NET 10 SDK. Tests use mock responses. |
| Docker | Run `bash scripts/test-docker.sh` on Linux with Docker, Compose v2, curl 7.82+ and OpenSSL. It picks a random port, tests startup, administration, persistence after container replacement and backup recovery, then removes the test project. |

Before submitting, review the [contribution guide](CONTRIBUTING.md#contributing-to-dayplify). User instructions are in the [documentation index](README.md). The [project home page](../README.en.md) lists current platform previews.
