# Set up and manage a Dayplify sync server

[简体中文](server.md)

The Dayplify server provides device sync, browser access and account management. The [desktop and mobile apps](../README.en.md) work locally without a server. With an existing sync account, [sign in from an app](guide.en.md#register-sign-in-and-switch-accounts) or [open Dayplify Web](#dayplify-web).

For a first installation, start on the computer that will run the server.

1. Choose [Docker Compose](#start-with-docker-compose), a native [Linux](#run-in-the-foreground-on-linux) or [Windows](#run-in-the-foreground-on-windows) process, or a [Windows service](#run-as-a-windows-service). Give the server its own data directory, separate from client workspaces.
2. Visit `http://127.0.0.1:45821/healthz`. Once you see HTTP 200 and `ok`, [enable web administration](#enable-web-administration) and [create an account](#manage-accounts-and-sessions). You can also open registration briefly, sign up in a native app and close registration. If you only have a browser, use the dashboard.
3. Test on the same computer with `http://127.0.0.1:45821`. Before connecting other devices, [set up HTTPS](#connect-other-devices). Use the same address and account to [check sync in both directions](guide.en.md#check-sync-status).

For an existing server, see [in-place upgrades](#upgrade-from-server-010-or-020-to-030) or [migration to another machine](#backup-restore-and-migration). The migration instructions cover multi-user servers. This version can’t read legacy single-user databases or snapshots.

## Which address to use

Substitute your own address for `https://sync.example.com`. Enter the base URL in native apps. The three web pages each have their own sign-in. Only the dashboard requires an admin token.

| Service | Address | Credentials |
| --- | --- | --- |
| Sync a desktop or mobile app | `https://sync.example.com` | Sync username and password |
| [Work on tasks in a browser](#dayplify-web) | `https://sync.example.com/web/` | Sync username and password |
| [Change your password or sign out a device](#sign-in-history-and-security) | `https://sync.example.com/account/` | Sync username and password |
| [Create accounts and manage registration](#enable-web-administration) | `http://127.0.0.1:45821/admin/` on the server, or an SSH tunnel | Separate admin token |

To change a port or data directory, see [Startup settings](#startup-settings). Before adding more users, review [limits and monitoring](#personal-and-team-deployments). If a request fails, [look up the symptom or status code](#troubleshooting).

## Start with Docker Compose

Use Docker Engine with Linux containers and Compose v2. We recommend [Docker Engine 28 or later](https://docs.docker.com/engine/network/port-publishing/#publishing-ports). On older releases, other machines on the same network segment may reach ports published to localhost.

Build from the repository or [load an offline image](#use-an-offline-image). Once the server is running, continue to [data volume and registration](#data-volume-and-registration).

### Build the image from source

Open a terminal at the repository root, next to `compose.yaml`. The first build needs network access to fetch base images and Rust dependencies.

```sh
docker compose up -d --build
docker compose ps
curl -i http://127.0.0.1:45821/healthz
```

Wait for `server` to show `healthy`. If the health endpoint returns 503, check whether the server process can read the configuration in the account database.

### Use an offline image

Choose the package for your host architecture. This example uses Linux ARM64. Extract the package, change to the directory containing its `compose.yaml` and load the image. The bundled Compose file uses that image directly, so you can skip compilation.

```sh
docker load -i dayplify-server-linux-arm64.tar.gz
docker compose up -d
docker compose ps
```

### Data volume and registration

Compose publishes the port on the host’s `127.0.0.1`. The container runs as UID/GID `10001:10001` and writes to a named volume mounted at `/data`. It creates `/data/server` on first launch and opens the existing database on subsequent starts. If you set `DAYPLIFY_DATA_DIR`, substitute that path for `/data/server` in the commands below.

Both self-registration and the dashboard start disabled. For a few accounts, leave registration closed and [use the dashboard](#enable-web-administration) to create them.

If people will register from other devices, [configure HTTPS](#connect-other-devices) first. **Anyone who can reach the service can create an account while registration is open.** When you’re ready, run this command in the Compose directory.

```sh
docker compose exec server dayplify-server registration /data/server open
```

Enter your HTTPS address in a [desktop or mobile app](guide.en.md#register-sign-in-and-switch-accounts). For tests on the server computer, you can use `http://127.0.0.1:45821`. Once everyone has registered, close registration and verify the setting. Existing accounts can still sign in and sync.

```sh
docker compose exec server dayplify-server registration /data/server closed
docker compose exec server dayplify-server registration /data/server status
```

### Restart or upgrade the container

Run `docker compose stop server` to stop the service and `docker compose up -d` to start it again. **Running `docker compose down -v` deletes the data volume.**

Before upgrading, [export a snapshot](#export-a-snapshot-from-the-volume) and note the current Compose project name. Keep that name to mount the original volume. For a source deployment, update the code and run `docker compose up -d --build`. For an offline deployment, load the new image and use the new Compose file with your existing `.env`. Start the service and check `/healthz`.

## Run directly on Linux or Windows

Both foreground examples include an initialization command. **Run `init` once for a new directory. Skip that line if you already have an account database.** For later starts, run `serve <data-directory> [port]`. Press Ctrl+C to stop. The default listener is `http://127.0.0.1:45821`.

You can [create accounts in the dashboard](#enable-web-administration) or open self-registration from another terminal. Registration settings take effect immediately and survive a restart. Closing registration leaves existing accounts active. [Set up HTTPS](#connect-other-devices) before signing in or registering from another device.

### Run in the foreground on Linux

Install a Rust toolchain, for example Rust 1.100. On Debian or Ubuntu, install `build-essential`, `pkg-config` and `libssl-dev` as well. Build and start the server from the repository root.

```sh
cargo build --release --locked -p dayplify-server
server=./target/release/dayplify-server
data="$HOME/.local/share/dayplify/server"
"$server" init "$data"
"$server" serve "$data"
```

Leave that terminal running. To open registration, start a second terminal at the repository root and run `./target/release/dayplify-server registration "$HOME/.local/share/dayplify/server" open`. After sign-up, repeat the command with `closed` in place of `open`. Use `status` to check the setting.

### Run in the foreground on Windows

In the release package, find `dayplify-server.exe` and open PowerShell in that directory.

If you’re building from source, install the Rust MSVC toolchain, MSVC C++ build tools and Windows SDK. Run `cargo build --release --locked -p dayplify-server` from the repository root and change to `target\release`.

```powershell
$data = Join-Path $env:LOCALAPPDATA 'DayplifySync\Server'
.\dayplify-server.exe init $data
.\dayplify-server.exe serve $data
```

For temporary self-registration, leave the server running and open another PowerShell window in the same directory.

```powershell
$data = Join-Path $env:LOCALAPPDATA 'DayplifySync\Server'
.\dayplify-server.exe registration $data open
```

After everyone has [registered in an app](guide.en.md#register-sign-in-and-switch-accounts), close registration and check the result in the second window.

```powershell
.\dayplify-server.exe registration $data closed
.\dayplify-server.exe registration $data status
```

### Run as a Windows service

The preview requires manual service registration. Put the executable in a permanent location managed by administrators. Give the service a separate data directory and run `init` if it’s new. The service account needs read and execute access to the program and read/write access to the data directory. Stop any foreground process using that directory first.

Replace the paths below with your actual absolute paths. Keep the service name `DayplifySync` and run the commands in an elevated PowerShell window.

```powershell
$binary = '"C:\Program Files\Dayplify\dayplify-server.exe" service "C:\ProgramData\Dayplify\Server" 45821'
sc.exe create DayplifySync binPath= $binary start= auto obj= 'NT AUTHORITY\LocalService'
Start-Service -Name DayplifySync
Get-Service -Name DayplifySync
```

To stop the service, run `Stop-Service -Name DayplifySync`. To use the [dashboard](#enable-web-administration), set the token file path in the service process environment and grant the service account read access to that file.

## Enable web administration

Anyone holding the admin token can create accounts, reset passwords and revoke sessions. Generate a dedicated token and keep it in a password manager. Sync passwords and device sessions can’t grant access to the dashboard.

Use 32–256 ASCII letters, digits or characters from `._~-`. Run `openssl rand -hex 32` in a private terminal. If you don’t have OpenSSL, use PowerShell.

```powershell
$bytes = [byte[]]::new(32)
[Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
[BitConverter]::ToString($bytes).Replace('-', '')
```

Configure the token for the process that runs the server. Keep token files and any container settings containing secrets out of source control and shared logs.

| Deployment | How to supply the token |
| --- | --- |
| Docker Compose | In `.env` beside `compose.yaml`, add `DAYPLIFY_ADMIN_TOKEN=` followed by the generated value. Restrict access with `chmod 600 .env`. [Shell variables take precedence](https://docs.docker.com/compose/how-tos/environment-variables/variable-interpolation/). Run `docker compose up -d --force-recreate server`. |
| Linux | Put just the token in a file readable only by authorized accounts. Before running `serve`, set `export DAYPLIFY_ADMIN_TOKEN_FILE="$HOME/.config/dayplify/admin-token"`, adjusting the path as needed. |
| Windows | Use a private UTF-8 text file without a BOM. Before a foreground start, set `$env:DAYPLIFY_ADMIN_TOKEN_FILE = 'C:\ProgramData\Dayplify\admin-token.txt'` to the actual path. A [Windows service](#run-as-a-windows-service) needs the variable in its own process environment. |

After changing the token, recreate the container or restart the service. To turn administration off, remove the token settings and any shell overrides, then recreate or restart. The server returns 404 for `/admin/` and the admin API while sync continues to work.

**On the server computer**, open the [local dashboard](http://127.0.0.1:45821/admin/) and enter the token on the page. Use loopback or HTTPS and keep the token out of URLs. The page holds it in memory until you sign out or reload.

**From another computer**, connect through an SSH tunnel. Substitute your own username and hostname in this command.

```sh
ssh -N -L 127.0.0.1:45822:127.0.0.1:45821 user@server.example.com
```

Leave the connection open and visit the [forwarded dashboard](http://127.0.0.1:45822/admin/). Choose English or Simplified Chinese. Select **Refresh** to update the overview. The **New registrations** switch controls sign-up in native apps. Changes apply immediately and persist across restarts.

### Manage accounts and sessions

Choose **Create account**, enter a username and type the password twice. Usernames allow 3–32 ASCII letters, digits, periods, hyphens or underscores and ignore case. Passwords allow 8–128 characters. The user can now choose **Sign in** in an app. Creating the account alone issues no session.

![Dashboard with account status, last sign-in and session counts](images/server-admin.en.png)

The directory shows 50 accounts per page. Jump to a page, filter by status or search by username or account ID. Totals at the top cover the whole instance. Select **Manage** on the account row or tap the arrow on a phone. The details page uses your browser’s time zone.

![Storage use and two sessions with separate controls to revoke each one](images/server-account.en.png)

| What you need to do | Action and effect |
| --- | --- |
| Sign out a device | Match the platform, issue time and short ID, then select **Revoke** beside the session. Other sessions stay active. **Revoke all** requires a fresh sign-in on every device. |
| Help someone who forgot a password | Select **Reset password** and confirm the new password. The old password and all existing sessions expire immediately. A reset clears a temporary lockout. Disabled accounts still need reactivation. |
| Deal with eight consecutive incorrect passwords | New sign-ins pause for 60 seconds. Existing sessions keep working. Wait until the indicated time or choose **Unlock**. |
| Suspend access | **Disable account** revokes all sessions and blocks sign-in and sync. Tasks and files stay on the server. Downloaded copies stay on devices. After **Enable account**, the user must sign in again. |
| Check disk use | Review database size including the write-ahead log, attachment count and total bytes. Identical files count once per account. Historical files can still count. A dash means the statistic is unavailable. |

Apps report the platform at sign-in to help identify sessions. Older sessions can lack a platform or issue time. The dashboard omits task text, file contents, passwords and session tokens.

Open **Activity log** for the latest 200 successful web administration actions, newest first. Entries show the time, operation and affected account where applicable. The log excludes command-line operations, regular sign-ins and failed requests.

Tools calling `GET /admin/api/overview` receive only the first page by default. Use `matched_accounts` to determine how many entries to fetch and iterate from `page=1`. Set `page_size` to 1–100, limit `q` to 64 characters and choose `enabled`, `locked` or `disabled` for the optional `status` filter.

## Connect other devices

On a phone, `127.0.0.1` points to the phone itself. Pick a hostname for your server and configure a trusted certificate. From the first sign-in, enter the same HTTPS base URL on each device, for example `https://sync.example.com`. Leave off `/v1` and `/admin`. Clients refuse plain HTTP outside loopback.

This configuration assumes Nginx and Dayplify run on the same host. Place the locations in a dedicated HTTPS `server` block for the sync hostname. Keep the [original request path in `proxy_pass`](https://nginx.org/en/docs/http/ngx_http_proxy_module.html#proxy_pass). Set the [request body limit](https://nginx.org/en/docs/http/ngx_http_core_module.html#client_max_body_size) to at least 25 MiB for full-size attachments.

```nginx
location = /web { return 308 /web/; }
location /web/ {
    proxy_pass http://127.0.0.1:45821;
    proxy_cache off;
}
location = /account { return 308 /account/; }
location /account/ {
    proxy_pass http://127.0.0.1:45821;
    proxy_cache off;
}
location /v1/ {
    client_max_body_size 25m;
    proxy_pass http://127.0.0.1:45821;
    proxy_cache off;
}
location / { return 404; }
```

Validate the configuration and reload Nginx. From another device, check the public hostname against this table. Keep the dashboard, metrics endpoint and backend HTTP port private.

| Path | Expected result without credentials |
| --- | --- |
| `/web/` and `/account/` | The task and account sign-in pages, respectively. |
| `/v1/tasks`, `/v1/me` and `/v1/info` | HTTP 401. These endpoints require sign-in. |
| `/admin/` and `/metrics` | HTTP 404. The public proxy leaves these paths private. |

## Dayplify Web

On the server computer, open [Dayplify Web locally](http://127.0.0.1:45821/web/). From another device, visit `/web/` on your sync server, for example `https://sync.example.com/web/`, or select **Dayplify Web** on the account page. If you already use a reverse proxy, forward both `/web/` and `/v1/` as in the [HTTPS example](#connect-other-devices).

Sign in with an existing sync account. The server includes the web app even when self-registration and administration are off. The page follows your browser language by default. You can switch between English and Simplified Chinese.

![Task list in Dayplify Web with checkboxes and stars](images/server-web.en.png)

After you sign in, you’ll see the tasks synced to this account. Create a list, add tasks or search by task name, note or list name. Open a task to edit its due date or notes, add a star, include it in **My Day** or mark it complete. You can restore deleted tasks and lists from **Recently Deleted**.

Select **Refresh** to see changes other devices have synced. The apps pick up your web edits the next time they sync. Use a [desktop or mobile app](guide.en.md) for local workspaces, offline edits, reminders, attachments and imports.

**Organize lists.** Update the server and all apps on the account first. Select the button next to **New list** in the sidebar to create a group. In **Edit list**, select the group or choose **No group** to move a list out. The pencil beside a group lets you rename it or ungroup the lists. Ungrouping keeps every list and task.

**Retry after a dropped connection.** If you lose the connection while creating a task, list or group, leave the original form and draft as they are. Retry when you reconnect. The page reuses the original request so you won’t create a duplicate. If you closed the form, reloaded the page or switched accounts, check whether the item already exists before trying again.

**Sign out when finished.** The page holds its token in memory. The session expires 30 minutes after sign-in, even while you’re active. The browser tries to sign out on reload or exit. On a shared computer, sign out explicitly. If you were offline when you left, sign in separately on the [account page](#sign-in-history-and-security) to revoke that session.

## Sign-in history and security

Server 0.3.0 and later include a personal account page even when the dashboard is off. Use your sync username and password on the [local account page](http://127.0.0.1:45821/account/). For remote access, replace the hostname in `https://sync.example.com/account/` with your own.

On Windows, select your avatar or **Manage account**. In Settings on Android, open **Accounts and sync**. On Apple devices, open **Accounts and Sync**. Choose **Sign-in history and security** for your current account. The link carries no username or token, so the browser asks you to sign in again. With an older app, open the address directly.

![Account page showing this browser session, other devices and recent activity](images/server-personal.en.png)

### If you lose a device or find an unfamiliar sign-in

Check **Active sessions** for platform, short ID, sign-in time, recent activity and expiry. **This session** identifies the browser tab you’re using. Each sign-in creates a session, so the same device can appear several times. Treat the platform reported by the app as a hint. Activity times update at most once every five minutes. They don’t show whether a device is online now or extend the session.

1. If you can identify the session, end it individually. Otherwise choose **Sign out everywhere else**.
2. If someone else may know your password, select **Change password**, verify the current password and enter a new one. Contact the administrator if you forgot the old password.
3. Changing the password or signing out everywhere else leaves only the current browser session active. Even the app that opened this page must sign in again. Files already downloaded stay on each device.

**Recent activity** shows the last 50 events for the account in the browser’s time zone. These include registration, successful sign-ins, failed password checks, sign-outs and password changes. You’ll also see administrator resets, suspensions, reactivations, unlocks and session revocations. The log excludes invalid and rate-limited requests, IP addresses, precise locations, device names, tokens and passwords. Events missing from older versions can’t be reconstructed.

### Browser and app sessions

The account page can only manage your account. Its session can’t read tasks or attachments or open the admin dashboard. The task and account pages use separate sign-ins. Each keeps a token in memory for up to 30 minutes. Regular app sync sessions last 90 days.

Select **Sign out** on a shared device. The browser attempts to sign out on reload or close. If you were offline, sign in again to revoke the old session.

## Upgrade from server 0.1.0 or 0.2.0 to 0.3.0

1. Stop the service and [create a snapshot](#backup-restore-and-migration). Keep this pre-upgrade copy in case you need to roll back.
2. Start the new version on the existing directory. Skip `init`. The account database upgrades automatically, preserving accounts, registration settings and valid sessions. Unknown historical dates stay blank.
3. Add the [proxy rule for `/account/`](#connect-other-devices) to existing reverse proxies. Test by signing in to the account page as a regular user.

Older binaries don’t enforce the restrictions on browser sessions. **Never open the upgraded directory with an older server.** To roll back, restore the snapshot you took before the upgrade. A restore closes registration and revokes sessions while retaining disabled account status, security events and web administration history from the snapshot.

## Backup, restore and migration

**Stop the service before backing up to a new directory.** A backup leaves the original registration setting alone. A restore closes self-registration and revokes all sessions on the restored server. Keep the original database and unsynced changes on your devices. Allow time to sign in again.

| Goal | Instructions |
| --- | --- |
| Back up a native installation | Choose [Windows commands](#windows-commands) or [Linux commands](#linux-commands). |
| Move a Docker installation | [Export the snapshot](#export-a-snapshot-from-the-volume) and [restore to a new directory](#restore-to-a-new-directory) on the destination host. |
| Reconnect devices | [Start with the devices that have recent edits or original files](#sync-devices-after-a-restore). |
| Switch phones or save local tasks | Follow [Backups and new devices](guide.en.md#backups-and-new-devices) in the app guide. |

The server stores accounts, Argon2id password hashes and session token digests in `accounts.db`. Each account has its own database and attachments under `users/<account-id>/`. A snapshot contains all accounts, password hashes, a SQLite snapshot of every workspace, attachments referenced by task history and a versioned manifest.

Databases and snapshots are unencrypted. Restrict access and keep an encrypted copy on another device. Store the admin token separately.

A directory containing `manifest.json` is a snapshot. The server won’t start from it. Leave the manifest in place, run `restore` to verify the snapshot and recover it to a new directory, then run `serve` on the restored directory.

### Back up or restore

For a native Windows or Linux installation, stop the foreground process or Windows service first. Choose a fresh destination for each backup or restore. Its parent directory must already exist.

#### Windows commands

Open PowerShell next to `dayplify-server.exe`. The example uses the [foreground setup](#run-in-the-foreground-on-windows). For a service, change `$data` to the directory in the service configuration.

```powershell
$data = Join-Path $env:LOCALAPPDATA 'DayplifySync\Server'
$backup = Join-Path (Split-Path -Parent $data) 'Backup-001'
.\dayplify-server.exe backup $data $backup
```

Look for `Verified` or `已验证` in the output and check the snapshot for `manifest.json` and `accounts.db`. If you only need a backup, restart the server from its original directory now.

To restore, keep the server stopped. Make sure `$data` points to the original directory and `$backup` to an existing snapshot. The next command creates the destination.

```powershell
$restored = Join-Path (Split-Path -Parent $data) 'Restored-001'
.\dayplify-server.exe restore $backup $restored
```

After verification, start a foreground process with `.\dayplify-server.exe serve $restored`. For a Windows service, update the data path in the service configuration and check that the service account can read and write the restored directory before starting it.

#### Linux commands

Press Ctrl+C in the [foreground terminal](#run-in-the-foreground-on-linux). Keep the `server` and `data` variables and pick a new name for this backup.

```sh
backup="$HOME/.local/share/dayplify/backup-001"
"$server" backup "$data" "$backup"
```

For a backup only, wait for verification and start the original database with `"$server" serve "$data"`.

To restore, make sure the server has stopped and `backup` points to an existing snapshot. Choose a fresh target directory.

```sh
restored="$HOME/.local/share/dayplify/restored-001"
"$server" restore "$backup" "$restored"
```

Once verification succeeds, run `"$server" serve "$restored"`. After restoring on either platform, [sign in again and sync each device](#sync-devices-after-a-restore).

### Export a snapshot from the volume

Open a Linux shell in the directory containing `compose.yaml`. Check the active data path. If you changed `DAYPLIFY_DATA_DIR`, replace `/data/server` with the current value. Use a fresh name in place of `backup-001` each time.

Run the commands in order. Wait for the second command to finish and verify the backup before restarting the service. Then export the completed snapshot to an archive.

```sh
docker compose stop server
docker compose run --rm server backup /data/server /data/backup-001
docker compose up -d server
umask 077
mkdir -p "$HOME/dayplify-backups"
archive="$HOME/dayplify-backups/backup-001.tar.gz"
(set -C; docker compose run --rm -T --entrypoint tar server -C /data/backup-001 -czf - . > "$archive")
tar -tzf "$archive"
```

Check the listing for `manifest.json` and `accounts.db` directly at the archive root. If you’re moving from Windows, [create a native snapshot](#back-up-or-restore) first. Run `tar.exe -C "$backup" -czf "$HOME\backup-001.tar.gz" .` and transfer the archive securely to the destination host.

### Restore to a new directory

Prepare the source and image on the destination host. Run `docker compose build server` if needed. Put a trusted backup at the path assigned to `archive`. If the same volume still holds the snapshot, skip extraction and replace `/data/import-001` with `/data/backup-001` in the restore command.

```sh
docker compose stop server
archive="$HOME/dayplify-backups/backup-001.tar.gz"
docker compose run --rm -T --entrypoint sh server -ec 'mkdir /data/import-001 && tar -C /data/import-001 -xzf -' < "$archive"
docker compose run --rm server restore /data/import-001 /data/restored-001
```

After verification, set `DAYPLIFY_DATA_DIR=/data/restored-001` in `.env`. Run `docker compose up -d server` and check `/healthz`. Use the new directory for future management commands and backups.

### Sync devices after a restore

During restore, the server verifies databases and attachments, keeps account IDs and starts a new sync generation for each account. **Sign in again on every device using the original address and account.** Keep that address pointed at the restored database. Avoid switching back and forth between databases.

1. Keep local data on every device. Start with devices that edited tasks, imported data or added attachments since the snapshot. Sign in and sync each one so it can verify previously acknowledged records and upload missing changes.
2. Sync the other devices again. Open tasks and attachments to check them. If changes are still waiting for recovery, check whether the device holding the originals has synced and whether the files are intact.
3. If a workspace doesn’t match the account, check which directory you restored. Never copy another account’s database into it.

## Startup settings

For a native process, set environment variables before launch and pass the directory and port as arguments to `serve`. With the bundled Compose file, put settings in `.env` beside `compose.yaml` and run `docker compose up -d --force-recreate server`.

| Variable | Defaults and use |
| --- | --- |
| `DAYPLIFY_PORT` | Compose publishes port `45821` on the host by default. The container port stays at `45821`. Adjust proxy settings, tunnels and local URLs if you change the host port. |
| `DAYPLIFY_DATA_DIR` | Compose uses this path inside the container, defaulting to `/data/server`. After a restore, point it and your management commands at the new directory. |
| `DAYPLIFY_LANG` | Set console output to `en` or `zh-Hans`. The dashboard has its own language selector. |
| `DAYPLIFY_BIND` | For native processes, supply a listener IP without a scheme or port. The default is `127.0.0.1`. Containers listen on `0.0.0.0` internally. The host controls port publishing. |
| `DAYPLIFY_ADMIN_TOKEN` | The bundled Compose file passes this [admin token](#enable-web-administration) to the server. Without a token, both the dashboard and admin API stay off. |
| `DAYPLIFY_ADMIN_TOKEN_FILE` | Path to a single-line UTF-8 token file without a BOM. Leave `DAYPLIFY_ADMIN_TOKEN` unset when using a file. For a custom container, mount the file read-only, grant UID 10001 read access and specify its path inside the container. |
| `DAYPLIFY_MAX_ACCOUNTS` | Positive integer per instance. The default is unlimited. Disabled accounts count. At the limit, self-registration and admin creation return 507. Existing accounts keep working. |
| `DAYPLIFY_PASSWORD_WORKERS` | Number of password checks and hashing operations that can run together. Default 4, range 1–64. |
| `DAYPLIFY_TRANSFER_WORKERS` | Sync, file transfers and web task reads and writes (`/v1/tasks`) share this limit. Default 8, range 1–256. Excess requests return 429. |
| `DAYPLIFY_METRICS_TOKEN` | Read-only token for metrics. Use the admin token format with a different value. Without this token, `/metrics` returns 404. |

## Personal and team deployments

For a personal or family server, keep the defaults, leave self-registration off and create accounts in the dashboard as needed. Try restoring a backup to a fresh directory before connecting more devices.

### Account and concurrency limits

For a shared instance, start with the following example in `.env`. Run `docker compose up -d --force-recreate server` to apply it. Adjust the values for available memory, attachment sizes and actual traffic.

```dotenv
DAYPLIFY_MAX_ACCOUNTS=500
DAYPLIFY_PASSWORD_WORKERS=4
DAYPLIFY_TRANSFER_WORKERS=8
```

The account limit only controls account creation. Monitor storage separately. Leave memory for request bodies, responses, password hashing and the operating system. Set timeouts and per-source rate limits on the proxy. Exclude credentials and request bodies from logs.

### Monitor the service

For a simple health check, request `/healthz`. To collect metrics with Prometheus, run `openssl rand -hex 32` to generate a separate `DAYPLIFY_METRICS_TOKEN`. Put the same value in the protected server configuration and the Prometheus credentials file.

Add this job under `scrape_configs`. The example runs Prometheus on the same host. For a monitoring container, use a private address the container can reach.

```yaml
- job_name: dayplify
  authorization:
    type: Bearer
    credentials_file: /etc/prometheus/secrets/dayplify
  static_configs:
    - targets: ['127.0.0.1:45821']
```

| What to watch | Metrics to check |
| --- | --- |
| Traffic and errors | Track rates for `dayplify_http_requests_total`, `dayplify_http_429_total` and `dayplify_http_5xx_total`. Sign-in lockouts count toward 429. HTTP 507 counts toward 5xx. |
| Accounts and sessions | Check `dayplify_accounts` and `dayplify_active_sessions` for account and active session counts. |
| Capacity | Compare `dayplify_password_workers_busy` and `dayplify_transfer_workers_busy` with the configured worker limits. |

Request counters reset on restart and exclude metrics scrapes. Metrics omit username and account labels. Monitor free space on the volume and backup duration separately.

### Run independent instances for different teams

Only one instance can write to a SQLite directory. Give each team its own hostname, Compose project and volume to keep accounts, sessions and tasks separate.

For example, create two private environment files. Set `DAYPLIFY_PORT=45821` in one and `DAYPLIFY_PORT=45822` in the other. Use different tokens for each instance. Clear matching shell variables so they won’t override the files. For an offline deployment, load the image first.

```sh
docker compose --env-file team-a.env -p dayplify-a up -d
docker compose --env-file team-b.env -p dayplify-b up -d
```

Route each hostname to its fixed port. Use the same `--env-file` and `-p` arguments for that project’s management commands. Back up and restore each project separately. Avoid routing one hostname across independent volumes or running multiple writers on a single volume. The server doesn’t support automatic sharding or multi-node failover for a single account database.

Before deployment, simulate the expected traffic and file sizes with synthetic accounts in an isolated environment. Record success rates and latency for sign-in, sync, file transfers and account searches. Time a restore from backup as well.

## Troubleshooting

| Symptom | What to check first |
| --- | --- |
| Container restarts repeatedly or fails its health check | Run `docker compose logs --tail=80 server`. Verify the port, token format, data path and read/write permissions. Check that only one instance uses the directory. |
| Local `/admin/` returns 404 or admin sign-in returns 401 | For 404, check the admin token configuration and recreate the container. For 401, verify the token you entered and look for shell overrides of `.env`. A sync session can’t grant admin access. |
| Registration returns 403 | Check the switch in the dashboard or run `registration <data-directory> status`. Restoring closes registration. Reopen it only for self-registration. |
| The server works locally but a phone can’t connect | Check the [HTTPS address and proxy rules](#connect-other-devices). On a phone, `127.0.0.1` points back to the phone. For LAN access on Android 17 or later, check [local network permission](guide.en.md#notifications-and-network-permissions). |
| An upload returns 413 | Check the 25 MiB limit per file and the proxy’s request body limit. |
| A request returns 429 | Check for a sign-in lockout or a full worker pool. Retry later. |
| Account creation returns 507 | Compare the number of accounts with `DAYPLIFY_MAX_ACCOUNTS`. Include disabled accounts. |
| Apps ask you to sign in after a restore | A restore revokes old sessions. Use the original address and account to [sync devices in order](#sync-devices-after-a-restore) and check tasks and attachments. |
| Accounts are missing after rebuilding | Stop the server and check the Compose project name, volume and `DAYPLIFY_DATA_DIR` before initializing anything. |
