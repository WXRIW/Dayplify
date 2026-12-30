# Import from Microsoft To Do

[简体中文](graph-import.md)

Dayplify imports lists, tasks and attachments from a Microsoft account or a local Graph JSON file. Each import copies the data into the active workspace. The originals stay in Microsoft To Do. Later edits in either app stay there.

Choose **Local workspace** for use on one device. To sync the imported items, update the server and apps first, then [sign in to the destination account](guide.en.md#register-sign-in-and-switch-accounts). The next sync uploads tasks and source records. Microsoft sign-in gives Dayplify access to your lists without switching workspaces.

| Import method | Details |
| --- | --- |
| [Sign in with Microsoft](#sign-in-with-microsoft) | Select lists to import or [save a JSON copy](#save-the-selected-microsoft-data) from the preview for later use. |
| [Open a local Graph JSON file](#import-a-local-graph-json-file) | Use an existing export or try the sample file first. |
| [Repeat an import](#what-happens-when-you-confirm) | Skip existing tasks and [fill gaps in older source records](#source-records-and-older-versions). |

## Sign in with Microsoft

Use a personal, work or school account in the [Windows, Android or Apple app](../README.en.md#get-started). The apps include a client ID, so you can sign in without registering an app. To use a different ID on Windows, see [Client ID and redirect URIs](#client-id-and-redirect-uris).

| Platform | Where to find **Sign in with Microsoft** |
| --- | --- |
| Windows | Open the **…** menu at the top right and choose **Import from Microsoft To Do**. |
| Android | Look under **Data migration** in Settings. |
| iPhone, iPad and Mac | Choose **Import from To Do** in Settings. |

1. In your system browser or the Apple sign-in window, choose the Microsoft account that holds your tasks. Check the app name before granting access. Along with standard sign-in permissions, Dayplify asks for the delegated Microsoft Graph permission [`Tasks.Read`](https://learn.microsoft.com/en-us/graph/permissions-reference#tasksread) by default.
2. Return to Dayplify and select your lists. On the **Access granted** screen, tap **Choose lists** on Android or **Choose Lists** on Apple devices. Clear **Include attachments** if you only need tasks and steps. Each batch can hold up to 64 MiB. Select fewer lists if you reach that limit.
3. Check the counts for new items, source records, skipped items and differences. Review any warnings about [reminders and files](#what-both-methods-import). On Windows, [recover missing attachments](#attachments-on-windows) while this preview is open. **Repeating an import won’t add files to existing tasks.**
4. Choose **Confirm import** to save the tasks to your workspace. If you only want a file, use **Save as JSON…** and close the preview once the save succeeds. Canceling the import keeps the file.

The Android and Apple apps still need testing with a live Microsoft account. Try a small list and check its steps, due dates, reminders and files before importing the rest.

Dayplify keeps Microsoft tokens in memory on this device. The Android and Apple apps use the Rust core’s OAuth 2.0 authorization code flow with PKCE. Apple devices present `ASWebAuthenticationSession` for sign-in. These apps don’t refresh tokens automatically. Sign in again if you leave the import screen or your session expires.

### Save the selected Microsoft data

Choose **Save as JSON…** in the online preview to save the source tasks from every list you selected. Even if the preview shows zero new tasks, the file includes the ones you imported earlier. You can open the file offline on any platform using Graph JSON import. Later edits in Dayplify leave this copy unchanged.

**Store the unencrypted file somewhere private.** It contains source IDs, tasks, steps and notes. Attachments retrieved during this import appear as Base64 data. It excludes sign-in tokens and any files you skipped or couldn’t download. Save again after recovering files in the Windows preview to include them.

## Import a local Graph JSON file

Dayplify reads a UTF-8 JSON file on your device. It leaves the file intact, skips Microsoft sign-in and ignores links in the file. Keep the original export and attachments for comparison. To try the process, download the [English sample](../samples/graph-todo.en.json).

| Platform | Where to select a file |
| --- | --- |
| Windows | In the **…** menu, choose **Import from To Do (Graph JSON)**. |
| Android | Open Settings and choose **Import To Do from a file** under **Data migration**. |
| iPhone, iPad and Mac | In Settings, open **Import from To Do** and select **Choose File…**. |

1. Open `graph-todo.en.json` in an empty local workspace. Expect one new list, two tasks and one attachment. You can close the preview here without saving anything.
2. Choose **Confirm import** and open **Travel expenses**. Look in **Submit expense report** for two steps and `invoice.txt`. Expand **Completed** to find **Check travel dates**.
3. Select the same file again in this workspace. This time, the preview skips one list and two tasks. The [Chinese sample](../samples/graph-todo.json) shares the same IDs. If you import both, the first version stays.

### Prepare your own JSON file

Combine all pages of Microsoft Graph results into one file, up to 64 MiB. Follow the sample’s structure, with tasks inside lists and steps and attachments inside tasks. Pagination links, missing required fields or corrupt attachment data stop the import.

| Level | What to include |
| --- | --- |
| Root object | A `value` array of lists. |
| [List](https://learn.microsoft.com/en-us/graph/api/resources/todotasklist?view=graph-rest-1.0) | Each list needs `id`, `displayName` and a complete `tasks` array. |
| [Task](https://learn.microsoft.com/en-us/graph/api/resources/todotask?view=graph-rest-1.0) | Each task needs `id`, `title` and `status`. |
| [Steps](https://learn.microsoft.com/en-us/graph/api/resources/checklistitem?view=graph-rest-1.0) and [attachments](https://learn.microsoft.com/en-us/graph/api/resources/taskfileattachment?view=graph-rest-1.0) | Nest `checklistItems` and `attachments` under their task. |

## What both methods import

The same rules apply to sign-in and file imports. Before confirming, check for warnings about ambiguous times and attachments that didn’t download.

| Microsoft To Do field | What appears in Dayplify |
| --- | --- |
| List, task, step and attachment IDs | Each ID belongs to its source and parent. Tasks with distinct IDs can have identical titles. |
| `title`, `status`, `importance` | Tasks keep their names. The `completed` status puts a task in Completed. A `high` priority gives it a star. |
| `createdDateTime`, `dueDateTime` | A missing or invalid creation time defaults to the import time. The due date keeps the original calendar date. |
| `isReminderOn`, `reminderDateTime` | Reminders accept UTC, explicit offsets, IANA names and Windows time zones. The preview flags any reminder it can’t schedule because the time is unclear. |
| `body.content`, `checklistItems` | Notes keep their text. HTML appears as plain text. Steps keep their order and check marks. |
| `attachments` | Each file needs a `name` and Base64 `contentBytes`. Dayplify checks the size if supplied and accepts up to 25 MiB per file. |
| `completedDateTime` | Completed tasks show the completion time in the device’s time zone. UTC, offsets and named zones that identify a single instant work. If the time is missing or ambiguous, the preview warns you and details show only the creation time. |
| Recurrence, categories, links, start date | Dayplify stores these fields for reference. The corresponding features remain inactive. Shared lists become personal lists. |

## What happens when you confirm

Closing the preview leaves the workspace untouched. When you confirm, Dayplify uses the data from the online preview or reads the local file again. If the data or the proposed additions changed, review a fresh preview. Dayplify saves the lists, tasks and pending sync operations together in SQLite.

Within a workspace, both methods match a list by Microsoft list ID and a task by list ID plus task ID. You can switch between file and sign-in imports without changing those rules.

| What you notice | What to check |
| --- | --- |
| An existing task didn’t change | Repeating an import preserves local edits and deletions. It adds new records or [fills gaps in source records](#source-records-and-older-versions). Existing steps and attachments stay as they were. |
| The skipped count includes new tasks | Check whether you deleted their destination list. Restore it from **Recently Deleted** and import again. |
| Two tasks share a name | Compare their IDs and lists. Moving a task to another list in Microsoft To Do can make it appear as a new task. |

## Source records and older versions

Older imports may lack source records. Return to the same workspace and choose the original lists or file. **Source records added** counts existing lists and tasks that will receive this information when you confirm. Dayplify skips items that already have it.

If a task is still complete but lacks a completion time, Dayplify can fill it in from a valid source time. Reopening the task hides that time. Completing it again records a new one.

Dayplify keeps a separate import record for each task. It retains the list, task, step and attachment metadata it received, including IDs, original dates, time zones, modification times and extension fields. File contents live separately. Missing fields and unavailable or excluded files can’t be recovered from the record. Large records split across files in the `files` directory, so copy that directory with the database when backing up.

Local workspaces keep these records on the device. Account workspaces sync them with tasks. **Update the server and every app on the account before importing.** Earlier versions can’t read these records.

## Attachments on Windows

Keep the preview open if it flags missing files. The first two options use files on your computer and need no additional Microsoft permission.

| Where the files are | What to choose in the preview |
| --- | --- |
| Downloaded in Microsoft To Do on this PC | [Match downloaded files from Microsoft To Do](#use-local-files) |
| Saved elsewhere on this PC | [Add files from this PC…](#use-local-files) |
| Still on Microsoft’s servers | [Authorize and retry attachments…](#authorize-and-retry) |

### Use local files

**Match downloaded files.** Open Microsoft To Do on this PC, sync the tasks and download their attachments. In the preview, choose **Match downloaded files from Microsoft To Do**. Only then does Dayplify read the local cache. It checks the list ID, task ID and task version and leaves the cache untouched. Tasks with incomplete downloads stay pending. Download the remaining files and try again. This option has been tested with Microsoft To Do 2.182 for Windows. Other versions may store the cache differently.

**Pick the files yourself.** Right-click an attachment in Microsoft To Do and choose **Save as**. Back in the preview, select the matching list and task. Choose **Add files from this PC…** and select all files for that task together. Check the filenames and the updated count.

If any tasks still lack files, you must agree to skip their attachments before confirming. A later import won’t fill these gaps for existing tasks.

### Authorize and retry

Windows requests [`Tasks.ReadWrite`](https://learn.microsoft.com/en-us/graph/permissions-reference#tasksreadwrite) only when you select **Authorize and retry attachments…**. Microsoft allows an app with this permission to read, edit and delete tasks. Dayplify checks that the account matches the preview, then uses GET requests only to retrieve the missing attachment lists and files. Your preview stays open and the Microsoft tasks stay unchanged. Closing Dayplify leaves the grant in place. Personal account holders can [revoke app access](https://account.live.com/consent/Manage).

If authorization or retrieval fails, you can still [use local copies](#use-local-files). The following table covers common retry conditions.

| What you notice | How the Windows app handles it |
| --- | --- |
| A pause while reading steps or files | Queries across tasks and downloads within a task share four concurrent requests. If Microsoft asks the app to wait, all new requests pause together. Results keep their original order. |
| HTTP 401 | Dayplify tries to refresh the token for the same account and repeats the request. It limits refresh attempts after repeated denials. The preview lists affected tasks and counts those marked as having files. |
| A file size differs from the reported value | Dayplify compares `contentBytes` in the file details with the [raw file from `/$value`](https://learn.microsoft.com/en-us/graph/api/taskfileattachment-get?view=graph-rest-1.0). Only if they match does it use the actual length and preserve the reported value as `graphReportedSize` in the JSON. |

## Windows import log

After retrieving tasks, the same window opens **Review import**. If it closes early or the import fails, look for a message below the import options if you started from Settings.

Open `%LOCALAPPDATA%\Dayplify` in File Explorer and find `import.log`. Both methods share this log. Read the last entries with the same `run` value. Look for `committed=true` before deciding whether to retry.

| Log entry | How far the import got |
| --- | --- |
| `stage=download` | Reading tasks, steps or attachments. Check progress, the last resource type, HTTP status and retry count. |
| `stage=preview result=failed` | Preview failed before any task was saved. Compare `code` with the message on screen. |
| `stage=review dialog=loaded` | The confirmation page opened. |
| `stage=review attachment_retry=complete` | The online retry finished. The `tasks` and `files` fields count successful recoveries. |
| `stage=review export=saved` | The JSON file is on disk. You still need to confirm to save tasks to this workspace. |
| `result=dismissed` | The window closed before confirmation. |
| `stage=refresh committed=true` | The database saved your tasks, even if refreshing the window failed afterward. |

The log stays on this PC. It omits accounts, tokens, request URLs, list and task content, filenames and paths. Once it reaches 512 KiB, the next write moves it to `import.log.1`. Dayplify keeps one previous log.

## Client ID and redirect URIs

The bundled app uses public client ID `74cd0121-aefb-4b96-96b5-5d41fb95eea9`. Its registration has two redirect URIs.

| App | Redirect URI | Client ID |
| --- | --- | --- |
| Windows | `http://localhost` | Uses the built-in ID by default. You can supply your own. |
| Android, iPhone, iPad and Mac | `msauth.com.wxriw.dayplify://auth` | Always uses the built-in ID. |

**Enter only the public Application (client) ID.** You don’t need to create a client secret. Keep secrets, authorization codes and access tokens out of both the ID field and project files.

For a custom ID on Windows, make sure you can register an app in your Microsoft Entra tenant.

1. Open **App registrations** in the [Microsoft Entra admin center](https://entra.microsoft.com/) and select **New registration**. Name the app Dayplify. Select **Accounts in any organizational directory and personal Microsoft accounts** as described in [Microsoft’s registration guide](https://learn.microsoft.com/en-us/graph/auth-register-app-v2).
2. Open **Authentication** and add the **Mobile and desktop applications** platform. Use `http://localhost` for the [system browser redirect URI](https://learn.microsoft.com/en-us/entra/msal/dotnet/acquiring-tokens/using-web-browsers).
3. Under **API permissions**, choose Microsoft Graph and add `Tasks.Read` under delegated permissions. Return to **Overview** and copy the **Application (client) ID**.
4. In Dayplify’s Microsoft sign-in window, expand **Configure application ID** and paste the ID. Once you sign in successfully, the app remembers it in `%LOCALAPPDATA%\Dayplify\microsoft-todo-client-id.txt`.

You can also set `DAYPLIFY_MICROSOFT_CLIENT_ID` before starting the app. For the default value, Dayplify takes the first valid ID it finds in the environment variable, the local file or the bundled configuration, in that order.

To ship a Windows build with your ID, replace `<GUID>` with the public client ID and run this command from the repository root.

```powershell
.\scripts\build-windows.ps1 -MicrosoftTodoClientId '<GUID>' -Zip
```
