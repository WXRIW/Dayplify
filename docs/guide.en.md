# Dayplify user guide

[简体中文](guide.md)

The desktop and mobile apps open in **Local workspace** the first time you use them. Tasks here stay on this device. You can start without an account. To use the same lists on several devices, [sign in to a sync account](#register-sign-in-and-switch-accounts) before adding or importing tasks. You can switch back to Local workspace at any time.

| What you want to do | Where to start |
| --- | --- |
| Install an app or use a browser | [Windows](#windows), [Android](#android), [iPhone, iPad and Mac](#iphone-ipad-and-mac), [Web](#web) |
| Manage tasks | [Add and complete tasks](#add-and-complete-tasks), [due dates and reminders](#due-dates-and-reminders), [find tasks](#find-tasks), [list groups](#list-groups) |
| Bring tasks over and sync them | [Import from Microsoft To Do](#import-from-microsoft-to-do), [register or sign in](#register-sign-in-and-switch-accounts), [check sync status](#check-sync-status) |
| Recover or back up data | [Find missing tasks and lists](#find-missing-tasks-and-lists), [back up or switch devices](#backups-and-new-devices) |
| Other topics | [Choose a language](#choose-a-language), [preview limits](#preview-limits) |

## Add and complete tasks

Open **Tasks** in the sidebar and type “Pick up the parcel after work”. Press Enter on your computer or tap the arrow next to the text field on your phone. Check off the task when you pick up the parcel. If you checked it off by mistake, open **Completed** and clear the check mark.

An expense report takes a few steps. Keep the paperwork with the task so you can see what’s still missing.

1. Select **New list** and name it “Travel”. Open that list and add “Submit expense report”.
2. Select the task name to open its details. Add “Download the invoice” and “Fill in the itinerary” as separate steps.
3. Use the notes to list the documents you need. After you download the invoice, attach it to the task and check off the first step. Each attachment can be up to 25 MiB.
4. Check off the second step when you finish the itinerary. Mark the whole task complete once you’ve submitted the report.

Each task belongs to one list. If you originally saved a to-do in **Tasks**, you can move it to Travel by changing the list in task details. Its steps and attachments move with it.

## Due dates and reminders

Use a due date to track a deadline and a reminder to get a notification. You can set either one or both.

Open the expense report and set its due date to Friday. To give yourself time to gather the paperwork, set a reminder for Thursday at 3 p.m.

If you miss a notification, check the settings on your device.

- [Windows](#windows) needs in-app reminders turned on. Keep Dayplify running.
- On [Android](#notifications-and-network-permissions), allow notifications. Reminders can arrive late without exact alarm access.
- On [iPhone, iPad and Mac](#iphone-ipad-and-mac), turn on **Local Reminders** in Settings and allow notifications.

## Find tasks

If you forget which list holds your expense report, search for “invoice”. The app finds the task through the “Download the invoice” step even though the task name doesn’t mention the invoice.

Desktop and mobile apps search task names, notes, steps and filenames. Windows also searches list names. The web app searches task names, notes and list names.

Sidebar views bring together tasks from different lists. Give your expense report a star and a due date and it will appear in Travel, **Important** and **Planned**. Check it off in any of those places and the others update too.

| View | What you can do |
| --- | --- |
| All | See tasks from every list. Expand **Completed** to include finished tasks. |
| Important | Find starred tasks. Select a star again to remove it. |
| Planned | Find tasks with a due date or a reminder. |
| Completed | Review finished tasks or clear a check mark to reopen one. |
| My Day | Tasks due today appear automatically. Add others from task details or the lightbulb’s **Suggestions**. The task keeps its list and due date when you remove it from this view or the day changes. |

If a task is missing, check the active workspace, then look in **Completed** and **Recently Deleted**. You have 30 days to [restore deleted tasks and lists](#find-missing-tasks-and-lists).

## List groups

You can keep lists such as Travel and Project updates together in a Work group. In the sidebar, select **New group** beside **New list** and type a name. Select the name or arrow to expand or collapse the group. When you ungroup lists, they return to the top level with all their tasks.

| Platform | Move a list | Manage the group |
| --- | --- | --- |
| Windows | Drag the list onto a group name or right-click the list and choose **Move to group** or **Remove from group**. | Right-click the group to add a list, rename the group or ungroup the lists. You can undo ungrouping right away. |
| Android | In the list’s top-right menu, choose **Move to group**. Select **No group** to move it out. | Use the menu next to the group name to add a list, rename the group or ungroup its lists. |
| iPhone, iPad and Mac | Drag a list onto the group name. You can also press and hold or right-click the list and choose **Move to Group**. | Press and hold or right-click the group name. |
| Web | Select a group in **Edit list**. | Select the pencil next to the group. |

Group names and membership sync. Expanding a group only affects the current view. Update the server and every app on the account before using groups. Older versions can’t read group records.

To give a list its own sidebar icon, put an emoji at the beginning of the name, as in “📚 Reading”. Rename the list to edit the whole name. Remove the emoji to restore the default icon.

## Windows

Install the .NET 10 runtime for your ZIP package (x64 or ARM64). Extract the whole archive, keeping the `zh-CN` folder beside `Dayplify.exe`. Double-click `Dayplify.exe` to start. The package includes the Windows App SDK. You can leave `dayplify-server.exe` closed if you only use the local workspace.

| Shortcut | What it does |
| --- | --- |
| Ctrl+L | Create a list. Type a name and press Enter or click elsewhere. Pressing Esc or leaving the name blank keeps the original title. Click a custom list’s title to rename it later. |
| Ctrl+N | Add a task. Enter a name and, if needed, a date or reminder. Hover over the plus sign to check the destination list. Press Enter or click the plus sign to add the task. Esc cancels. |
| Ctrl+S | Save task details immediately. Dayplify also saves when you pause typing. Use the picker at the top to move the task to another list. Press Enter after a step to add another, or click an existing step to rename it. |
| Ctrl+F | Search task names, notes, steps, list names and attachment names. Select **Completed** to show or hide finished tasks. |
| Alt+← | Return from Settings with your draft intact. Save it before switching workspaces. |

**Sort a list.** Open the **…** menu at the top right and choose **Sort**. Choose importance, due date or name. The sort button beside the title reverses the order. Click × to return to the default order. In a narrow window, look below the title for those controls. A background color applies to that list on this PC.

**Attach files.** Choose **Add file** in task details. Hold Ctrl or Shift to select several files at once. Each file can be up to 25 MiB. If one fails, the files that succeeded stay attached.

**Adjust the window.** My Day shows the completed and total counts next to the date. A short line on the left marks the selected task. Opening details may shrink the sidebar to icons. Hover over one to see the list name or use the menu at the top left to expand the sidebar. Dayplify remembers the size, position and maximized state of the window. Use **Restore Down** to return to the previous size.

Open **Settings** at the bottom of the sidebar or in the **…** menu. Theme and reminder settings apply to all workspaces on this PC. Turning reminders off preserves the times you set. Keep Dayplify running to receive notifications.

## Android

The preview APK uses a debug signature and requires Android 8.0 or later. The default package runs on ARM64. The universal package also supports x86_64. **Uninstalling the app or clearing storage removes local tasks and unsynced changes.**

Tap **Add a task**, enter a name and tap the up arrow or the keyboard’s Done key. Tap the task name to open its details. Use **Save** after editing the name, notes or a pending step. Stars, dates, reminders, existing steps and attachments save as you change them. Use the system file picker to attach a file or save a copy.

### Split screen and shortcuts

Below 600 dp, open the list drawer from the top left. At 600–839 dp, lists stay visible beside tasks. At 840 dp and wider, you can see lists, tasks and details together. Rotating the device or resizing a window keeps your selection and draft. If your device supports predictive back, swipe from the edge to preview the previous screen. Cancel the gesture to keep typing.

Use the system share menu to send text or links to Dayplify. Long-press the app icon to add or find a task. The home screen widget shows the first three unfinished tasks in My Day. On Android 12 or later, open **App colors** in Settings to change To Do blue to **Material dynamic colors**.

### Notifications and network permissions

If reminders arrive late, check notification permission and exact alarm access in Settings. Android may delay reminders without exact alarms. Dayplify checks the schedule after a clock change, an app update or the first unlock after a restart. Open the app again after a force stop.

On Android 17 or later, tap **Allow connections to local servers** in **Accounts and sync** or on the sign-in or registration form to reach a server on your local network. You can work offline and reach public servers without this permission.

## iPhone, iPad and Mac

You’ll need iOS or iPadOS 16 or later, or macOS 13 or later.

- **Mac.** The DMG runs on Apple Silicon and Intel. The preview uses an ad hoc signature and hasn’t been notarized. If macOS blocks a copy from another computer, run the original build on the Mac that produced it or build locally in Xcode.
- **iPhone and iPad.** On an Apple Silicon Mac, extract the `iOS-Simulator-arm64` ZIP and drag `Dayplify.app` into a running simulator. For a physical device, configure your development team and App Group and sign the build.

Type a name at the bottom and press Return to add a task. In task details, choose **Done** to save the name, list, due date, reminder and notes. To mark the task complete, check it off in the list. Changes to stars, completion status, My Day, steps and attachments take effect immediately.

On iPhone and iPad you can share content to Dayplify, use Shortcuts and add a My Day widget. On iOS 17 or later, check off tasks directly in the widget. iPad also supports multiple windows and drag and drop. To set up notifications, select **Local Reminders** in Settings and grant access. Dayplify schedules the next 60 reminders in time order.

| Mac shortcut | Action |
| --- | --- |
| ⌘N | Add a task |
| ⇧⌘N | Create a list |
| ⌘S | Save |
| ⌥⌘N | Open quick entry |
| ⌃⌥N | Open quick entry from another app. Enable the global shortcut in Settings first. |

## Web

Open `/web/` on your sync server, for example `https://sync.example.com/web/`. Sign in with an existing sync account to create lists, search for tasks, change due dates and check off finished work. Select **Refresh** to see changes from other devices. Your apps pick up web edits the next time they sync.

The browser shows the current account’s online data. Use a desktop or mobile app for offline editing, reminders, attachments and imports. Sign out before leaving a shared computer. The [web guide](server.en.md#dayplify-web) includes a screenshot and more instructions.

## Import from Microsoft To Do

Switch to the workspace that should receive the tasks. Open the **…** menu on Windows, **Data migration** in Android Settings or **Import from To Do** in Settings on Apple devices.

[Sign in with Microsoft](graph-import.en.md) to read your lists, or try the [offline instructions](graph-import.en.md#import-a-local-graph-json-file) with the [sample file](../samples/graph-todo.en.json). In an empty workspace, you’ll get one list and two tasks. Repeat the import to see Dayplify skip those items.

An import makes a one-time copy. Your originals stay in Microsoft To Do. Check attachments before confirming because a repeat import skips files you left out. **Save as JSON…** in the online preview writes an unencrypted copy of the source data and any attachments retrieved.

## Register, sign in and switch accounts

Ask your administrator for the server address or [set up your own server](server.en.md). Enter the same HTTPS base URL on every device, such as `https://sync.example.com`. Leave off `/web/`, `/account/` and `/v1/`. Use `127.0.0.1` only for tests on the machine running the server.

| Platform | Where to add an account |
| --- | --- |
| Windows | Select **Local workspace** or your username at the top left. You can also choose **Manage account** in Settings. |
| Android | Open **Accounts and sync** in Settings and tap **Add an account**. |
| iPhone, iPad and Mac | Open **Settings and Import** and select the current workspace. Choose **Add an Account** under **Accounts and Sync**. |

Enter the server address, username and password and choose **Sign in**. If the server allows registration, choose **Register** to create an account and sign in. Use 3–32 ASCII letters, digits, underscores, periods or hyphens for the username. Usernames ignore case. Passwords must be 8–128 characters long.

Each account keeps its own lists, tasks, attachments and sync progress. You can keep editing in an account workspace offline. When you’re back online, switch to that account to resume syncing.

Switching workspaces keeps you signed in. Reminders and widgets follow the active workspace. Save drafts first, especially in other windows on Apple devices, where switching clears temporary edits across windows. Anyone sharing the same unlocked system profile can select saved accounts. Use separate operating system users for privacy.

### Check sync status

1. On the first device, check that you see your sync username. Add “Check travel dates” under **Tasks**. Choose **Sync now** and wait for **Synced**.
2. On a second device, sign in to the same account and choose **Sync now**. Find the task, mark it complete and sync again. You can also use the web app, select **Refresh** and mark the task complete there.
3. Sync the first device once more. Look for “Check travel dates” under **Completed**.

Windows checks for changes about every 20 seconds while running. Android and Apple apps check when they return to the foreground and about every 20 seconds while open. Android also refreshes in the background when the system allows it.

| What you see | What to do |
| --- | --- |
| Different tasks on two devices | Compare the server addresses, usernames and active workspaces. |
| Waiting to sync | The first sync hasn’t finished. Check the address and connection, then choose **Sync now**. |
| Pending changes | Keep your local data. Retry in the same account when online. The count includes changes waiting for verification or missing files. |
| Missing files or waiting for recovery | Attachments download on demand, up to 25 MiB each. Sync the device holding the originals first, then retry on the other device. If you just restored a server, follow the [recovery steps](server.en.md#sync-devices-after-a-restore). |
| Sign in again | Use the original address and username. If sign-in fails again, ask the administrator to check for a disabled or temporarily locked account. |

### Sign out and manage devices

Signing out removes the credentials saved on this device. Your files and pending changes stay in place. Sign back in with the same server and account to continue. Signing out online revokes the current session. An offline sign-out can leave it active on the server. App sessions expire after 90 days. Sign in again on each device when prompted.

To change your password or sign out another device, open **Sign-in history and security** or visit `/account/` on your server. Sign in again in the browser. The [account page](server.en.md#sign-in-history-and-security) requires server 0.3.0 or later and uses a 30-minute session. If you forget your password, contact your administrator. Server operators can refer to the [deployment guide](server.en.md#personal-and-team-deployments).

## Find missing tasks and lists

**Your lists look empty after sign-in.** Switch to **Local workspace** or your previous account. Your tasks stay in the workspace where you saved them.

**You deleted something by mistake.** Open **Recently Deleted** within 30 days, select the item and choose **Restore**. If you deleted its list too, restore the list first. You can recover only saved changes.

**Two devices edited the same task.** Check **Earlier versions** in task details. On Android, look for **Previous task name** or **Previous note**. Tap **Use this version** to edit the text and save it.

Edits to separate lines of a note can merge, even when the lines are adjacent. Dayplify can also combine a step rename on one device with a check mark on another. If changes conflict, the modification time and then the operation ID determine which version you see. Keep device clocks accurate. Restoring a task preserves changes made while it was deleted.

## Backups and new devices

Check which workspace holds your tasks. Server snapshots include only data that reached the server. Keep separate copies of local tasks and unsynced changes.

1. On the old device, switch to the account you want to move. Choose **Sync now** and make sure no changes are pending.
2. On the new device, sign in with the same address and account. Check important lists and open a few attachments to make sure they download.
3. Keep the old device’s data until you finish checking. On Android, uninstalling the app or clearing storage deletes local copies.

To back up a desktop workspace, quit Dayplify and copy the entire workspace folder, including `dayplify.db` and `files`. Copying just the database leaves out attachments and some import metadata. A local backup includes only locally available attachments.

| Platform | Where to find the data |
| --- | --- |
| Windows | Under `%LOCALAPPDATA%\Dayplify`, look in `Offline` for local tasks and `Profiles\<profile>` for each account. Windows protects sessions in `accounts.bin` for the current user. |
| Android | The private app folders are `no_backup/Offline` and `no_backup/Profiles/<profile>`. Android Keystore protects sessions. System cloud backup and device transfer are disabled. |
| Mac | Look in `Offline` and `Profiles` under `~/Library/Application Support/Dayplify/`. Sessions live in Keychain. |
| iPhone and iPad | The app uses `Library/Application Support/` in its App Group container. Keychain holds the sessions. |

Apple apps leave older `Personal/` libraries in place. You’ll need to migrate those separately. If you host the server, make a separate [server backup](server.en.md#backup-restore-and-migration). Graph JSON saved during import omits later edits in Dayplify.

## Choose a language

Dayplify follows your app or device language. It supports English and Simplified Chinese and falls back to English for other languages. Switching languages preserves task text, list names, notes, filenames, dates and sync history.

- On Windows, run `Dayplify.exe --language en-US` to choose a language for one launch. You can also specify `en-GB` or `zh-CN`. For the Windows app or server, set `$env:DAYPLIFY_LANG = 'en'` or `'zh-Hans'` in PowerShell before launch. The app’s command-line option takes precedence.
- Android 13 and later have per-app language settings. Earlier versions follow the device language. On iPhone, iPad and Mac, choose a language for Dayplify in system settings and reopen the app.
- The web app follows your browser by default. You can change languages on the page.

## Preview limits

Keep the Windows app running to receive reminders. Android and Apple devices need notification permission. The preview lacks mobile push, a Windows tray icon, recurring tasks, manual sorting and shared lists across accounts.

Task databases, attachments and backups are unencrypted. You can restore deleted items in the app for 30 days. Older history and files remain on disk until cleaned up. Performance with large libraries still needs testing. See the [project home page](../README.en.md) for preview versions.
