# Dayplify 同步服务部署指南

[Read in English](server.en.md)

Dayplify 同步服务支持多设备同步、网页版任务和账号管理。仅使用本机空间时，安装[客户端](../README.md)即可。已有同步账号可直接[登录客户端](guide.md#注册登录与切换)或[使用网页版](#网页版任务)。

首次部署按以下顺序进行。

1. 通过 [Docker Compose](#用-docker-compose-启动) 启动服务，或直接在 [Linux](#linux-前台运行) 或 [Windows](#windows-前台运行) 上运行。Windows 另支持[注册为系统服务](#windows-服务)。服务端数据目录应与客户端资料库分开。
2. 访问 `http://127.0.0.1:45821/healthz`。看到 HTTP 200 和 `ok` 后，[启用管理页](#启用-web-管理)并[创建账号](#管理账号与会话)。也可以临时开放注册，用客户端注册后立即关闭。只有浏览器时请用管理页建号。
3. 同机测试用 `http://127.0.0.1:45821`。要让其他设备接入，请先[配置 HTTPS](#让其他设备同步)，再用同一个地址和账号[验证双向同步](guide.md#检查同步状态)。

已有服务器时，先确认是[原地升级](#从服务端-010-或-020-升级到-030)还是[换机迁移](#备份恢复与迁移)。下面的迁移步骤适用于多用户服务器。当前版本无法读取早期单用户数据库或快照。

## 选对登录入口

把示例中的 `https://sync.example.com` 换成你的地址。客户端只填根地址。任务页、个人中心和管理页需要分别登录，只有管理员用到管理令牌。

| 功能 | 访问地址 | 登录凭据 |
| --- | --- | --- |
| 在电脑或手机上同步 | `https://sync.example.com` | 同步账号和密码 |
| [在浏览器里处理任务](#网页版任务) | `https://sync.example.com/web/` | 同步账号和密码 |
| [改密码或退出其他设备](#登录记录与安全) | `https://sync.example.com/account/` | 同步账号和密码 |
| [建号、管理用户或开放注册](#启用-web-管理) | 在服务器本机访问 `http://127.0.0.1:45821/admin/`，也可用 SSH 隧道 | 独立的管理员令牌 |

服务启动后需要改端口或数据目录，可查[启动配置](#启动配置)。准备让多人使用时，请先看[容量限制和监控](#从自用到多人部署)。如果已经遇到错误，可以[按现象或状态码排查](#常见问题)。

## 用 Docker Compose 启动

需要支持 Linux 容器的 Docker Engine 和 Compose v2。建议使用 [Docker Engine 28 或更新版本](https://docs.docker.com/engine/network/port-publishing/#publishing-ports)。旧版中，即使只向本机发布端口，同一网段的其他主机也可能连得上。

可从源码构建，也可[载入离线镜像](#使用离线镜像)。启动后按[数据卷和注册开关](#数据卷和注册开关)中的步骤创建第一个账号。

### 从源码构建镜像

在源码根目录找到 `compose.yaml`，从这个目录运行下面的命令。首次构建需要联网下载基础镜像和 Rust 依赖。

```sh
docker compose up -d --build
docker compose ps
curl -i http://127.0.0.1:45821/healthz
```

等 `server` 的状态变为 `healthy`。如果健康检查返回 503，先确认服务进程能读到账号库的配置。

### 使用离线镜像

选择与主机架构匹配的包。以下以 Linux ARM64 为例。解压后进入离线包中 `compose.yaml` 所在目录，载入镜像再启动。随包配置直接引用这个镜像，主机上无需编译。

```sh
docker load -i dayplify-server-linux-arm64.tar.gz
docker compose up -d
docker compose ps
```

### 数据卷和注册开关

Compose 把端口发布到宿主机的 `127.0.0.1`。容器进程以 `10001:10001` 的 UID 和 GID 运行，数据写到挂载在 `/data` 的命名卷。第一次启动会自动创建 `/data/server`，后续启动沿用原库。改过 `DAYPLIFY_DATA_DIR` 时，请把下文命令里的 `/data/server` 换成实际路径。

自助注册和管理页默认都关闭。只给自己或家人用，建议[开启管理页](#启用-web-管理)后直接建号，保持自助注册关闭。

如果要让用户自己注册，先为其他设备配好 [HTTPS](#让其他设备同步)。**注册开放期间，任何能连接服务的人都能创建账号。** 准备好以后，在 Compose 目录中运行下面的命令。

```sh
docker compose exec server dayplify-server registration /data/server open
```

在[电脑或手机上的客户端](guide.md#注册登录与切换)里填写正式的 HTTPS 地址。同机测试也可用 `http://127.0.0.1:45821`。完成注册后关闭入口并确认状态。已创建的账号可以继续登录和同步。

```sh
docker compose exec server dayplify-server registration /data/server closed
docker compose exec server dayplify-server registration /data/server status
```

### 重启与升级容器

日常停服用 `docker compose stop server`，启动用 `docker compose up -d`。**执行 `docker compose down -v` 会连数据卷一起删除。**

升级前[导出快照](#从数据卷导出)，记下当前 Compose 项目名。升级时沿用这个名字才能挂载原卷。源码部署更新代码后执行 `docker compose up -d --build`。离线部署先载入新镜像，换用新包里的 Compose 文件，保留原来的 `.env`，再启动服务。最后检查 `/healthz`。

## 直接运行 Linux 或 Windows 版

下面的前台示例都包含初始化步骤。**只有全新目录需要执行一次 `init`。已有账号库请跳过这一行。** 平时用 `serve <数据目录> [端口]` 启动服务，按 Ctrl+C 停止。默认监听 `http://127.0.0.1:45821`。

可以[打开管理页建号](#启用-web-管理)，也可以另开终端临时开放自助注册。注册开关即时生效，重启后仍保留设置。关掉注册后已有账号照常使用。跨设备注册或登录前，请先[配置 HTTPS](#让其他设备同步)。

### Linux 前台运行

先准备 Rust 工具链，例如 Rust 1.100。Debian 和 Ubuntu 上还需安装 `build-essential`、`pkg-config` 和 `libssl-dev`。在源码根目录编译并启动。

```sh
cargo build --release --locked -p dayplify-server
server=./target/release/dayplify-server
data="$HOME/.local/share/dayplify/server"
"$server" init "$data"
"$server" serve "$data"
```

让这个终端保持运行。如需自助注册，在源码根目录另开终端，执行 `./target/release/dayplify-server registration "$HOME/.local/share/dayplify/server" open`。用户注册完毕，把末尾的 `open` 换成 `closed` 再执行一次。换成 `status` 可以查看当前设置。

### Windows 前台运行

在发布包里找到 `dayplify-server.exe`，从该目录打开 PowerShell。

从源码编译时，先装好 Rust MSVC 工具链、MSVC C++ 生成工具和 Windows SDK。在源码根目录执行 `cargo build --release --locked -p dayplify-server`，再进入 `target\release`。

```powershell
$data = Join-Path $env:LOCALAPPDATA 'DayplifySync\Server'
.\dayplify-server.exe init $data
.\dayplify-server.exe serve $data
```

如需自助注册，让服务继续运行，在同一目录另开一个 PowerShell 窗口。

```powershell
$data = Join-Path $env:LOCALAPPDATA 'DayplifySync\Server'
.\dayplify-server.exe registration $data open
```

等用户在[客户端注册](guide.md#注册登录与切换)后，在第二个窗口里关闭注册并查看状态。

```powershell
.\dayplify-server.exe registration $data closed
.\dayplify-server.exe registration $data status
```

### Windows 服务

预览包需要手动注册服务。先把程序放进由管理员维护的固定目录。为服务准备独立的数据目录，新目录用 `init` 初始化。服务账号需要读取和执行程序、读写数据目录的权限。如果前台进程正在使用这个目录，先停止它。

把下面的路径改成实际的绝对路径。在管理员 PowerShell 中执行命令，服务名保留为 `DayplifySync`。

```powershell
$binary = '"C:\Program Files\Dayplify\dayplify-server.exe" service "C:\ProgramData\Dayplify\Server" 45821'
sc.exe create DayplifySync binPath= $binary start= auto obj= 'NT AUTHORITY\LocalService'
Start-Service -Name DayplifySync
Get-Service -Name DayplifySync
```

停止服务用 `Stop-Service -Name DayplifySync`。要用[管理页](#启用-web-管理)，请在服务进程的环境中设置令牌文件路径，并确认服务账号能读到该文件。

## 启用 Web 管理

持有管理员令牌的人可以创建账号、重置密码和撤销会话。请单独生成一个令牌，保存在密码管理器里。同步账号密码和设备会话都不能用作管理令牌。

令牌长度为 32 至 256 个字符，允许英文字母、数字和 `._~-`。在私密终端执行 `openssl rand -hex 32` 即可生成。没有 OpenSSL 时，可以在 PowerShell 里运行下面的命令。

```powershell
$bytes = [byte[]]::new(32)
[Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
[BitConverter]::ToString($bytes).Replace('-', '')
```

根据启动方式，把令牌交给服务进程。请把令牌文件和含有令牌的容器配置留在服务器上，避免提交或分享。

| 部署方式 | 如何配置 |
| --- | --- |
| Docker Compose | 在 `compose.yaml` 旁的 `.env` 里写入 `DAYPLIFY_ADMIN_TOKEN=生成的令牌`，替换等号右边的值。用 `chmod 600 .env` 限制访问。[Shell 中的同名变量优先](https://docs.docker.com/compose/how-tos/environment-variables/variable-interpolation/)。执行 `docker compose up -d --force-recreate server`。 |
| Linux | 将令牌单独存入仅授权账号可读的文件。在运行 `serve` 前设置 `export DAYPLIFY_ADMIN_TOKEN_FILE="$HOME/.config/dayplify/admin-token"`，按实际位置调整路径。 |
| Windows | 把令牌保存到仅授权账号可读的 UTF-8 无 BOM 文件。前台启动前设置 `$env:DAYPLIFY_ADMIN_TOKEN_FILE = 'C:\ProgramData\Dayplify\admin-token.txt'`。[Windows 服务](#windows-服务)需要在服务自己的进程环境里设置此变量。 |

更换令牌后，重新创建容器或重启服务。要关闭管理功能，请清除令牌配置和 Shell 中的同名变量，再重建容器或重启服务。关闭后 `/admin/` 和管理 API 返回 404，同步接口照常可用。

**在服务器本机管理**时，打开[本机管理页](http://127.0.0.1:45821/admin/)，在页面上输入令牌。请只用回环地址或 HTTPS，避免把令牌放进网址。令牌只保存在页面内存里，退出或重新加载后需要再次输入。

**远程管理**时，建议从自己的电脑建立 SSH 隧道。把下面的用户名和主机名换成实际值。

```sh
ssh -N -L 127.0.0.1:45822:127.0.0.1:45821 user@server.example.com
```

保持连接，打开[隧道中的管理页](http://127.0.0.1:45822/admin/)。页面支持简体中文和英文。点“刷新”获取最新统计。“新账号注册”开关控制客户端自助注册，修改后立即生效，重启服务也会保留。

### 管理账号与会话

点“新建账号”，填写用户名，输入两次密码。用户名接受 3 至 32 个英文字母、数字、点、连字符或下划线，忽略大小写。密码为 8 至 128 个字符。建号成功后，用户在客户端点“登录”即可。创建账号本身不会产生会话。

![管理页列出账号状态、上次登录时间和会话数](images/server-admin.png)

列表每页显示 50 个账号。可以跳页、按状态筛选，也可以搜索用户名或账号 ID。顶部统计涵盖整个实例。点账号所在行的“管理”，手机上点右侧箭头，就能看到账号详情。时间按浏览器所在时区显示。

![账号详情显示存储用量和两个可分别撤销的会话](images/server-account.png)

| 管理功能 | 操作和影响 |
| --- | --- |
| 退出某台设备 | 按平台、签发时间和短编号找到会话，点旁边的“撤销”。其他会话仍有效。点“全部撤销”会让所有设备重新登录。 |
| 用户忘了密码 | 点“重置密码”，确认新密码。旧密码及所有旧会话立即失效，临时锁定也会解除。已停用的账号仍需单独启用。 |
| 密码连续输错 8 次 | 新登录暂停 60 秒，已有会话继续有效。可以等到提示的时间，也可以点“解除锁定”。 |
| 暂停账号访问 | 点“停用账号”撤销全部会话，阻止登录和同步。服务端任务、附件和设备已下载的数据都会保留。点“启用账号”后用户需要重新登录。 |
| 核对存储占用 | 查看数据库大小（含写入日志）、附件文件数和总字节数。相同内容在同一账号内只计一次，历史附件也可能计入。“—”表示统计暂不可用。 |

平台由客户端在登录时报告，只能辅助辨认设备。旧版客户端和迁移前的会话可能缺少平台或签发时间。管理页不会显示任务正文、附件内容、密码或会话令牌。

“操作记录”按时间从新到旧显示最近 200 条成功的网页管理操作，包括时间、操作和涉及的账号。命令行操作、普通登录和失败请求不在这里。

通过 `GET /admin/api/overview` 读取账号时，默认只返回第一页。请根据 `matched_accounts` 从 `page=1` 开始逐页读取。`page_size` 可设为 1 至 100，`q` 最长 64 个字符，`status` 可选 `enabled`、`locked` 或 `disabled`。

## 让其他设备同步

手机上的 `127.0.0.1` 指向手机自己。给服务器选定一个域名，配置受信任的证书。每台设备从首次登录起都填写同一个 HTTPS 根地址，例如 `https://sync.example.com`。末尾不要加 `/v1` 或 `/admin`。客户端会拒绝回环地址以外的明文连接。

下面的配置假设 Nginx 与 Dayplify 运行在同一台主机上。把它放进同步域名专用的 HTTPS `server` 块中。[`proxy_pass` 保留原请求路径](https://nginx.org/en/docs/http/ngx_http_proxy_module.html#proxy_pass)，[请求体上限](https://nginx.org/en/docs/http/ngx_http_core_module.html#client_max_body_size)至少设为 25 MiB，以便上传附件。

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

检查配置并重新加载 Nginx。在另一台设备上访问公网域名，按下表核对结果。管理页、指标接口和后端明文端口都应留在内网。

| 访问路径 | 未登录时的预期结果 |
| --- | --- |
| `/web/` 和 `/account/` | 分别显示任务页和个人中心的登录表单。 |
| `/v1/tasks`、`/v1/me` 和 `/v1/info` | HTTP 401，需要登录。 |
| `/admin/` 和 `/metrics` | HTTP 404，公网代理不转发这些请求。 |

## 网页版任务

在运行服务的电脑上打开[本机网页版](http://127.0.0.1:45821/web/)。其他设备访问同步地址下的 `/web/`，例如 `https://sync.example.com/web/`，或在个人中心点“网页版任务”。已有反向代理需要按 [HTTPS 配置示例](#让其他设备同步)转发 `/web/` 和 `/v1/`。

使用已有的同步账号登录。任务页随服务端提供，即使自助注册和管理页都关闭也能使用。页面默认跟随浏览器语言，可以手动切换简体中文和英文。

![网页版任务列表中可以勾选完成或点星标](images/server-web.png)

登录后，网页会显示当前账号已经同步的任务。你可以新建列表和任务，按任务名称、备注或列表名搜索，打开任务修改截止日期和备注，也可以加星标、加入“我的一天”或勾选完成。误删的任务和列表可以从“最近删除”恢复。

要查看其他设备刚同步的改动，点“刷新”。在网页上保存的修改会在客户端下次同步时出现。使用本机空间、离线编辑、设置提醒、添加附件或导入任务时，请打开[电脑或手机客户端](guide.md)。

**整理列表。** 先更新服务端和同一账号下的所有客户端。点侧栏“新建列表”旁的按钮建组。在“编辑列表”中选择组名，或者选“不分组”移出。点组名旁的铅笔可以重命名或解散组。解散组会保留全部列表和任务。

**提交时断网。** 新建任务、列表或分组时如果没收到结果，先保留原来的表单和内容。联网后原样重试会沿用同一次创建请求，避免重复创建。已经关掉表单、重新加载网页或切换过账号时，请先检查项目是否已经存在。

**用完后退出。** 页面只在内存里保存令牌。登录满 30 分钟会话就会过期，期间的操作不会续期。重新加载或离开页面时浏览器会尝试退出。使用共用电脑时请主动退出。断网导致退出失败时，可以另行登录[个人中心](#登录记录与安全)撤销这次会话。

## 登录记录与安全

服务端 0.3.0 起内置个人中心，无需启用管理员后台。用自己的同步账号和密码登录[本机个人中心](http://127.0.0.1:45821/account/)，远程访问则打开 `https://sync.example.com/account/`，换成自己的域名即可。

在 Windows 上点头像或“管理帐户”，其他平台打开设置里的“账号与同步”。选择当前账号的“登录记录与安全”。这个链接不带账号或令牌，进入浏览器后需要重新登录。旧版客户端用户也可以直接访问上面的网址。

![个人中心列出当前网页会话、其他登录设备和近期安全记录](images/server-personal.png)

### 发现陌生登录或丢了设备

在“有效会话”里对照平台、短编号、登录时间、最近活动和到期时间。“当前登录”指眼前的网页。每次登录都会产生单独的会话，所以同一设备可能出现多次。平台由客户端报告，只供参考。最近活动最多每 5 分钟更新一次，不能用来判断设备此刻是否在线，也不会延长会话。

1. 能辨认出具体会话时，单独退出那次登录。无法确定时，选“退出其他所有登录”。
2. 如果怀疑密码泄露，点“修改密码”，验证原密码后设置新密码。忘记原密码请联系管理员。
3. 修改密码或退出其他所有登录后，只保留当前网页的会话。刚才打开此页的客户端也需要重新登录。撤销会话不会清除设备已经下载的资料。

“近期安全记录”按浏览器本地时间显示这个账号最近 50 条事件。包括注册、登录成功、密码校验失败、退出和改密，也包括管理员的重置、停用、启用、解锁和撤销会话操作。无效或被限流的请求不会计入。记录中不含 IP、精确位置、设备名称、令牌或密码，旧版没有保存的历史无法补齐。

### 网页和客户端的会话

个人中心只允许管理本人账号，不能读取任务、附件或进入管理后台。任务页和个人中心需要分别登录。两个页面都只在内存中保存令牌，会话有效期各为 30 分钟。普通客户端的同步会话有效期为 90 天。

在共用设备上，请主动点“退出登录”。浏览器刷新或关闭时会尝试退出，如果当时断网，可以重新登录并撤销上一次会话。

## 从服务端 0.1.0 或 0.2.0 升级到 0.3.0

1. 停服并[制作快照](#备份恢复与迁移)。保留这份升级前的备份，方便回退。
2. 用新版程序从原数据目录启动，跳过 `init`。账号库会自动升级，保留账号、注册设置和有效会话。未知的历史时间会留空。
3. 现有反向代理需要加上 [`/account/` 的转发规则](#让其他设备同步)。用普通账号登录个人中心验证。

旧程序无法识别网页会话的权限限制。**请勿让旧程序直接打开升级后的目录。** 需要回退时，从升级前的备份恢复。恢复会关闭注册、撤销会话，保留备份时的停用状态、安全记录和网页管理记录。

## 备份、恢复与迁移

**先停服，再把数据备份到新目录。** 备份保留原库的注册设置。恢复会关闭新库的自助注册并撤销全部会话。请保留原库和设备上还没同步的修改，安排好重新登录的时间。

| 目的 | 操作 |
| --- | --- |
| 备份直接运行的服务端 | 选择 [Windows 命令](#windows-命令)或 [Linux 命令](#linux-命令)。 |
| 迁移 Docker 服务 | [从数据卷导出](#从数据卷导出)快照，到目标主机[恢复到新目录](#在新目录恢复)。 |
| 恢复后接入设备 | [先同步有新改动或持有附件原件的设备](#恢复后重新同步)。 |
| 只想换手机或保存本机任务 | 按客户端的[备份与换机说明](guide.md#备份与换机)操作。 |

`accounts.db` 保存账号、Argon2id 密码哈希和会话令牌摘要。各账号的数据库与附件分别位于 `users/<账号标识>/`。服务端快照包括所有账号、密码哈希、各资料库的 SQLite 快照、任务历史引用的附件和版本清单。

数据库和快照都未加密。请限制访问，在另一台设备上保留加密副本。管理员令牌另行保管。

含 `manifest.json` 的目录是快照，不能直接启动服务。请保留清单，先用 `restore` 校验并还原到新目录，再对新目录执行 `serve`。

### 备份与恢复

直接运行 Linux 或 Windows 服务端时，先停止前台进程或 Windows 服务。每次备份和恢复都要使用尚不存在的目标目录，父目录需事先建好。

#### Windows 命令

在 `dayplify-server.exe` 所在目录打开 PowerShell。下面沿用[前台运行](#windows-前台运行)的路径，服务模式请把 `$data` 换成服务实际使用的目录。

```powershell
$data = Join-Path $env:LOCALAPPDATA 'DayplifySync\Server'
$backup = Join-Path (Split-Path -Parent $data) 'Backup-001'
.\dayplify-server.exe backup $data $backup
```

看到“已验证”或 `Verified` 后，在快照中核对 `manifest.json` 和 `accounts.db`。只做备份，到这里就可以用原目录重新启动。

需要恢复时让服务保持停止。确认 `$data` 指向原数据目录，`$backup` 指向已有快照。下面的命令会新建恢复目录。

```powershell
$restored = Join-Path (Split-Path -Parent $data) 'Restored-001'
.\dayplify-server.exe restore $backup $restored
```

校验成功后，前台用 `.\dayplify-server.exe serve $restored` 启动。Windows 服务需要先改配置中的数据目录，确认服务账号能读写新目录再启动。

#### Linux 命令

在[运行服务的终端](#linux-前台运行)按 Ctrl+C 停服，沿用 `server` 和 `data` 变量。给这次备份取一个新名字。

```sh
backup="$HOME/.local/share/dayplify/backup-001"
"$server" backup "$data" "$backup"
```

只需备份时，校验成功后执行 `"$server" serve "$data"` 继续使用原库。

要从快照恢复，请先确认服务已经停止，`backup` 指向已有的快照，再执行下列命令。

```sh
restored="$HOME/.local/share/dayplify/restored-001"
"$server" restore "$backup" "$restored"
```

通过校验后执行 `"$server" serve "$restored"`。Windows 和 Linux 恢复后都需要[重新登录并同步各设备](#恢复后重新同步)。

### 从数据卷导出

在 `compose.yaml` 所在目录打开 Linux Shell。核对服务正在用的数据目录。如果改过 `DAYPLIFY_DATA_DIR`，请相应替换 `/data/server`。每次备份换一个新名字，下面用 `backup-001` 示范。

按顺序执行。第二条命令完成备份并通过校验后，才重新启动服务。随后从快照导出压缩包。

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

检查文件清单，压缩包根目录应直接包含 `manifest.json` 和 `accounts.db`。从 Windows 迁移时，先用[原生备份命令](#备份与恢复)生成快照，再运行 `tar.exe -C "$backup" -czf "$HOME\backup-001.tar.gz" .`，将压缩包安全传到目标主机。

### 在新目录恢复

在目标主机准备好源码和镜像，必要时执行 `docker compose build server`。把可信的快照压缩包放到 `archive` 指向的位置。若快照仍在同一数据卷，可以跳过解压，在最后一条命令中把 `/data/import-001` 换成 `/data/backup-001`。

```sh
docker compose stop server
archive="$HOME/dayplify-backups/backup-001.tar.gz"
docker compose run --rm -T --entrypoint sh server -ec 'mkdir /data/import-001 && tar -C /data/import-001 -xzf -' < "$archive"
docker compose run --rm server restore /data/import-001 /data/restored-001
```

通过校验后，在 `.env` 中设置 `DAYPLIFY_DATA_DIR=/data/restored-001`，运行 `docker compose up -d server` 并检查 `/healthz`。今后的管理和备份命令都要指向新目录。

### 恢复后重新同步

恢复时服务端会核对数据库和附件，保留账号标识，为每个账号生成新的同步代次。**所有设备都要用原地址和账号重新登录。** 同一地址请固定使用恢复后的库，避免和原库交替运行。

1. 保留每台设备上的本地资料。备份后改过任务、导入过数据或添加过附件的设备先逐台登录并同步。客户端会核对之前已确认的记录，补传本地修改。
2. 让其他设备再同步一次，打开任务和附件核对。如果仍显示“等待恢复”，先检查持有原件的设备是否已经同步，再看原文件是否完整。
3. 如果提示资料库与账号不匹配，先检查恢复的是哪个目录。不要把另一个账号的数据库复制进来。

## 启动配置

直接运行程序时，在启动进程前设置环境变量。数据目录和端口通过 `serve` 的参数传入。使用仓库里的 Compose 文件时，把配置写入 `compose.yaml` 旁的 `.env`，再执行 `docker compose up -d --force-recreate server`。

| 环境变量 | 默认值和用法 |
| --- | --- |
| `DAYPLIFY_PORT` | Compose 发布到宿主机的端口，默认 `45821`。容器内端口固定为 `45821`。改动后同步调整代理、隧道和本机网址。 |
| `DAYPLIFY_DATA_DIR` | Compose 指定的容器内数据目录，默认 `/data/server`。恢复后改用新目录，管理命令也要跟着改。 |
| `DAYPLIFY_LANG` | 控制终端输出语言，可选 `zh-Hans` 或 `en`。管理页可以单独切换。 |
| `DAYPLIFY_BIND` | 直接运行时填写监听 IP，默认 `127.0.0.1`，省略协议和端口。容器内部监听 `0.0.0.0`，端口发布由宿主机控制。 |
| `DAYPLIFY_ADMIN_TOKEN` | 随附的 Compose 文件用它传入[管理员令牌](#启用-web-管理)。未配置令牌时，管理页和管理 API 都关闭。 |
| `DAYPLIFY_ADMIN_TOKEN_FILE` | 指向只含一行令牌的 UTF-8 无 BOM 文本文件。与 `DAYPLIFY_ADMIN_TOKEN` 二选一。自行启动镜像时可只读挂载文件，授权 UID 10001 读取，填容器内的路径。 |
| `DAYPLIFY_MAX_ACCOUNTS` | 实例允许的账号总数，填正整数，默认不限。停用账号也计数。达到上限后，自助注册和管理员建号都返回 507，已有账号可照常使用。 |
| `DAYPLIFY_PASSWORD_WORKERS` | 同时处理的密码校验和哈希任务数，默认 4，范围 1 至 64。 |
| `DAYPLIFY_TRANSFER_WORKERS` | 同步、附件传输和网页任务读写（`/v1/tasks`）共用的并发上限，默认 8，范围 1 至 256。超过时返回 429。 |
| `DAYPLIFY_METRICS_TOKEN` | 指标接口的只读令牌，格式与管理令牌相同，值必须不同。留空时 `/metrics` 返回 404。 |

## 从自用到多人部署

个人或家庭使用可以保留默认值，关闭自助注册，需要时从管理页建号。接入更多设备前，建议在新目录里试一次恢复，确认备份可用。

### 控制账号数量和并发请求

下面是一组多人使用的示例值。写进 `.env` 后用 `docker compose up -d --force-recreate server` 应用，再根据内存、附件大小和实际访问量调整。

```dotenv
DAYPLIFY_MAX_ACCOUNTS=500
DAYPLIFY_PASSWORD_WORKERS=4
DAYPLIFY_TRANSFER_WORKERS=8
```

账号上限只控制能否新建账号，磁盘空间需要单独监控。同步和传输附件时，给请求体、响应、密码哈希和操作系统留出内存。代理上设置超时和按来源限流，避免把凭据或请求正文写进日志。

### 监控服务

只检查服务是否正常可以请求 `/healthz`。要让 Prometheus 抓取指标，请用 `openssl rand -hex 32` 单独生成 `DAYPLIFY_METRICS_TOKEN`，把相同的值分别存入受限的服务配置和 Prometheus 凭据文件。

以下示例假定 Prometheus 在同一台主机上运行。将这段配置放在 `scrape_configs` 下。监控进程在容器内时，请把目标换成容器可以访问的私网地址。

```yaml
- job_name: dayplify
  authorization:
    type: Bearer
    credentials_file: /etc/prometheus/secrets/dayplify
  static_configs:
    - targets: ['127.0.0.1:45821']
```

| 关注点 | 指标和读法 |
| --- | --- |
| 请求量和错误 | 查看 `dayplify_http_requests_total`、`dayplify_http_429_total`、`dayplify_http_5xx_total` 的增长率。登录锁定计入 429，507 计入 5xx。 |
| 账号和会话 | `dayplify_accounts` 和 `dayplify_active_sessions` 分别统计账号和有效会话。 |
| 并发使用情况 | 将 `dayplify_password_workers_busy` 和 `dayplify_transfer_workers_busy` 与配置的并发上限对照。 |

请求计数器随服务重启归零，抓取指标本身不计入请求数。指标不含用户名或账号标签。还要单独监控卷的剩余空间和备份耗时。

### 为不同团队运行独立实例

一个 SQLite 数据目录只能由一个实例写入。要隔离团队的账号、会话和任务，可以给每个团队分配独立域名、Compose 项目和数据卷。

例如，准备两个限制读取权限的环境文件，分别设置 `DAYPLIFY_PORT=45821` 和 `DAYPLIFY_PORT=45822`。每个实例使用自己的令牌。清除 Shell 中可能覆盖这些值的同名变量。离线部署请先载入镜像。

```sh
docker compose --env-file team-a.env -p dayplify-a up -d
docker compose --env-file team-b.env -p dayplify-b up -d
```

每个域名固定代理到对应端口。管理各实例时沿用相同的 `--env-file` 和 `-p` 参数，按项目分别备份和恢复。避免把一个域名的请求轮流发送到不同卷，也不能让多个实例同时写入同一卷。单个账号库目前不支持自动分片或多节点故障转移。

启用前，在独立测试环境中用虚构账号模拟预期并发量和附件大小。记录登录、同步、传输附件和搜索账号的成功率与延迟，再测一次从备份恢复服务需要多久。

## 常见问题

| 现象 | 先检查什么 |
| --- | --- |
| 容器反复重启或健康检查失败 | 运行 `docker compose logs --tail=80 server`。核对端口、令牌格式、数据目录及读写权限，确认目录只有一个实例在用。 |
| 本机 `/admin/` 返回 404 或管理登录返回 401 | 404 时确认已配置管理令牌并重建容器。401 时检查输入的令牌和 Shell 中覆盖 `.env` 的同名变量。普通同步会话无法管理服务器。 |
| 注册返回 403 | 在管理页查看注册开关，或运行 `registration <数据目录> status`。恢复后注册会关闭，需要时再开放。 |
| 本机能用，手机连不上 | 检查 [HTTPS 地址和代理规则](#让其他设备同步)。手机上填 `127.0.0.1` 只会连到手机本身。Android 17 及以上还要核对[局域网权限](guide.md#通知和网络权限)。 |
| 上传附件返回 413 | 先确认单文件没有超过 25 MiB，再检查代理的请求体上限。 |
| 请求返回 429 | 查看登录是否锁定、并发请求是否达到上限，稍后重试。 |
| 创建账号返回 507 | 核对 `DAYPLIFY_MAX_ACCOUNTS`，总数里包括停用账号。 |
| 恢复后要求重新登录 | 恢复会撤销原会话。用原地址和账号[按顺序同步](#恢复后重新同步)，核对任务和附件。 |
| 重建容器后找不到账号 | 暂停服务，核对 Compose 项目名、数据卷和 `DAYPLIFY_DATA_DIR`。确认前请勿重新初始化。 |
