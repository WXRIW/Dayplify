<p align="center">
  <img src="apps/apple/Icons/macOS.xcassets/AppIcon.appiconset/Icon-128@2x.png" width="128" height="128" alt="Dayplify app icon">
</p>

<h1 align="center">Dayplify</h1>

<p align="center"><a href="README.md">简体中文</a></p>

Dayplify is an open-source to-do app with native clients for Windows, Android, iPhone, iPad and Mac.

You can manage tasks offline without an account. To pick up the same list on another device, [host a sync server](#sync-across-devices). The server also gives you access to your tasks in a browser.

## Features

- Add a to-do to **Tasks** and check it off when you’re done. Make separate lists for projects, groceries or trips. [Group related lists](docs/guide.en.md#list-groups) in the sidebar.
- [Break a task into steps](docs/guide.en.md#add-and-complete-tasks) and check them off individually. Keep notes and files such as receipts with the task. Each attachment can be up to 25 MiB.
- Set [due dates and reminders](docs/guide.en.md#due-dates-and-reminders) independently. If an expense report is due Friday, you can ask Dayplify to remind you on Thursday afternoon.
- Star important tasks and open **Planned** to see tasks with due dates or reminders. [Search across lists](docs/guide.en.md#find-tasks) by task name, note or filename in the native apps.
- [Import lists, tasks and attachments from Microsoft To Do](#import-from-microsoft-to-do). Review the contents before saving them.

<p align="center">
  <img src="docs/images/windows.png" width="72%" alt="Task lists and an invoice task with a step, reminder and attachment on Windows">&nbsp;
  <img src="docs/images/android.png" width="24%" alt="Tasks, stars and step progress on Android">
</p>

<details>
<summary>View screenshots for macOS, iPhone, iPad and the web</summary>

<p align="center">
  <img src="docs/images/macos.png" width="74%" alt="Task lists, steps and attachments on macOS">&nbsp;
  <img src="docs/images/ios.png" width="21.2%" alt="Open and completed tasks on iPhone">
</p>

<p align="center">
  <img src="docs/images/ipados.png" width="32%" alt="Task list and details side by side on iPad">&nbsp;
  <img src="docs/images/server-web.en.png" width="64%" alt="All tasks in Dayplify Web">
</p>

</details>

## Get started

- [Windows](docs/guide.en.md#windows) 0.1.10 supports x64 and ARM64. Install the matching .NET 10 runtime, extract the entire ZIP and open `Dayplify.exe`.
- [Android](docs/guide.en.md#android) 0.1.1 requires Android 8.0 or later. Use the default APK for ARM64 or the universal APK for x86_64. Both previews use debug signing.
- [iPhone, iPad and Mac](docs/guide.en.md#iphone-ipad-and-mac) 0.1.2 requires iOS 16, iPadOS 16 or macOS 13 or later. The Mac preview is unnotarized. The iOS package runs in Simulator. Sign your own build for a physical device.
- [Dayplify Web](docs/server.en.md#dayplify-web) comes with the sync server. Append `/web/` to the server address and sign in with an existing sync account.

Open **Tasks** or create a list, then enter your first to-do. The [user guide](docs/guide.en.md) covers keyboard shortcuts, saving changes and setting up notifications on each platform.

## Sync across devices

For use on one device, keep tasks and attachments in **Local workspace**. **Signing in leaves those tasks on the original device.** Switch back to Local workspace to see them again.

To sync tasks, enter the same HTTPS address on each device and [sign in to the same account](docs/guide.en.md#register-sign-in-and-switch-accounts) before adding or importing them. You can keep editing offline. The apps sync your changes when you reconnect. To [check sync in both directions](docs/guide.en.md#check-sync-status), create a task on your computer and mark it complete on your phone.

Run the server with [Docker Compose](docs/server.en.md#start-with-docker-compose) or directly on [Linux](docs/server.en.md#run-in-the-foreground-on-linux) or [Windows](docs/server.en.md#run-in-the-foreground-on-windows). Self-registration starts closed. An administrator can [create accounts in the dashboard](docs/server.en.md#manage-accounts-and-sessions). Follow the [deployment guide](docs/server.en.md) to [set up HTTPS](docs/server.en.md#connect-other-devices) before connecting other devices.

## Import from Microsoft To Do

Switch to the workspace where you want the tasks, then [sign in with Microsoft](docs/graph-import.en.md). Choose your lists and review the tasks and attachments before confirming. Dayplify makes a one-time copy. The originals stay in Microsoft To Do, and later edits in either app stay there.

To try an [offline import](docs/graph-import.en.md#import-a-local-graph-json-file) without signing in to Microsoft, open the [travel expenses sample](samples/graph-todo.en.json).

## Data and backups

Task databases, attachments and backups are unencrypted. A server snapshot includes only data that has synced. Back up [local workspaces](docs/guide.en.md#backups-and-new-devices) and [server data](docs/server.en.md#backup-restore-and-migration) separately before upgrading the server and clients together. See [preview limits](docs/guide.en.md#preview-limits) for current restrictions.

<!-- source-only -->
## Build from source

The [development guide](docs/development.en.md) covers build tools and commands for [Windows](docs/development.en.md#windows), [Android](docs/development.en.md#android), [iOS and macOS](docs/development.en.md#ios-and-macos).

Run `cargo test --locked --workspace` from the repository root to test the shared core and sync server. To try the server locally, run `docker compose up -d --build` and [create the first account](docs/server.en.md#data-volume-and-registration).

See the [documentation index](docs/README.md) and [contribution guide](docs/CONTRIBUTING.md#contributing-to-dayplify) for more details. [Report security issues privately](docs/SECURITY.md#reporting-a-security-issue).
<!-- /source-only -->

## License

Dayplify uses the [MIT License](LICENSE). Third-party components retain their own licenses and copyright notices.
