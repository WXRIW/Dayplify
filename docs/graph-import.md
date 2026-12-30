# 从 Microsoft To Do 导入

[Read in English](graph-import.en.md)

Dayplify 支持通过 Microsoft 账号或本地 Graph JSON 文件导入列表、任务和附件。导入会在当前空间中创建一份副本，原任务保留在 Microsoft To Do。此后两边的修改互不影响。

仅在当前设备使用时，选择“本机空间”即可。跨设备使用前，请先更新同步服务和各端应用，再[登录目标同步账号](guide.md#注册登录与切换)。导入的任务和源资料会在下次同步时上传。登录 Microsoft 只用于读取数据，不会切换 Dayplify 空间。

| 导入方式 | 说明 |
| --- | --- |
| [登录 Microsoft 账号](#登录-microsoft-账号) | 选择要导入的列表。也可在预览时[另存为 JSON](#保存本次读取的文件)，稍后导入。 |
| [从本地 Graph JSON 文件导入](#从本地-graph-json-文件导入) | 读取已有导出文件。首次使用可先导入示例文件。 |
| [重复导入](#确认前后) | 跳过已有任务，可为旧版导入的项目[补存源资料](#源资料和旧版本)。 |

## 登录 Microsoft 账号

[Windows、Android 和 Apple 客户端](../README.md#第一次使用)都可以直接登录个人、工作或学校账号。正常使用无需注册 Microsoft 应用。Windows 上如需换用自己的注册信息，见[客户端 ID 和回调地址](#客户端-id-和回调地址)。

| 平台 | 在哪里点“登录 Microsoft 账号” |
| --- | --- |
| Windows | 点右上角的“…”，选择“从 Microsoft To Do 导入”。 |
| Android | 打开“设置”，找到“数据迁移”。 |
| iPhone、iPad 和 Mac | 在“设置”中点“从 To Do 导入”。 |

1. 在系统浏览器或 Apple 的系统登录窗口里，选择存有待办事项的 Microsoft 账号。授权前核对应用名称。除标准登录权限外，默认只申请 Microsoft Graph 的 [`Tasks.Read` 委托权限](https://learn.microsoft.com/zh-cn/graph/permissions-reference#tasksread)。
2. 回到 Dayplify 选择列表。Android 和 Apple 客户端会先显示“授权成功”，点“选择列表”继续。默认勾选“包含附件”。只想要任务和步骤时可以取消勾选。每次最多读取 64 MiB，超过时分几批选。
3. 在预览里逐项核对新增、补存源资料、跳过和差异的数量，留意[提醒时间和附件](#两种方式能迁移哪些内容)。Windows 提示附件没读全时，请在这个窗口里先[补齐附件](#windows-附件读取)。**再次导入不会给已有任务补文件。**
4. 点“确认导入”把任务写入当前空间。只想保存文件时，等“另存为 JSON…”成功后直接关闭预览。取消导入会保留另存的文件。

Android 和 Apple 客户端还没用真实 Microsoft 账号验证过。建议先选一个小列表，确认步骤、截止日期、提醒和附件都正确，再处理其余列表。

Microsoft 令牌只保存在本机内存中。Android 和 Apple 客户端共用 Rust 核心的 OAuth 2.0 授权码流程和 PKCE，Apple 设备通过 `ASWebAuthenticationSession` 登录。这些平台不会自动刷新令牌。离开导入界面或会话过期后，需要重新登录。

### 保存本次读取的文件

在线预览里点“另存为 JSON…”，可以保存所选列表里的全部源任务。即使预览显示新增 0 项，已经导入过的任务也在文件里。文件保留源 ID、步骤、备注和读到的附件，任何客户端都能用 Graph JSON 入口打开。之后在 Dayplify 里的编辑不会写回这个文件。

**请妥善保管这份未加密的 JSON。** 文件中有任务内容和用 Base64 编码的附件，没有登录令牌。跳过或未读到的附件也不在其中。如果在 Windows 上补齐了附件，请重新保存一份。

## 从本地 Graph JSON 文件导入

这个入口只读设备上的 UTF-8 JSON 文件，无需登录 Microsoft，也不会打开文件里的链接。先留好原始导出和附件，再用[中文示例](../samples/graph-todo.json)熟悉预览和确认两个步骤。

| 平台 | 在哪里选择文件 |
| --- | --- |
| Windows | 在右上角的“…”里选“导入 To Do 数据（Graph JSON）”。 |
| Android | 打开“设置”，在“数据迁移”下点“从文件导入 To Do 数据”。 |
| iPhone、iPad 和 Mac | 在“设置”里打开“从 To Do 导入”，点“选择文件…”。 |

1. 在空白的本机空间打开 `graph-todo.json`。预览里应有 1 个新列表、2 个新任务和 1 份附件。只想试读文件，到这里关闭窗口即可。
2. 点“确认导入”，打开“差旅示例”。查看“提交报销材料”里的 2 个步骤和 `发票示例.txt`，再展开“已完成”找“核对出差日期”。
3. 在同一空间再选一次文件。此时预览会跳过 1 个列表和 2 个任务。[英文示例](../samples/graph-todo.en.json)用了相同的 ID，两个示例先导入哪份就保留哪份。

### 准备自己的 JSON 文件

请把 Microsoft Graph 返回的各页数据合并成一份文件，按示例将任务放进列表，再把步骤和附件放进任务。文件上限为 64 MiB。文件中还留有分页链接、必填字段不全或附件损坏时，导入会停止。

| 层级 | 文件内容 |
| --- | --- |
| 根对象 | `value` 是列表数组。 |
| [列表](https://learn.microsoft.com/en-us/graph/api/resources/todotasklist?view=graph-rest-1.0) | 每个列表都需要 `id`、`displayName` 和完整的 `tasks` 数组。 |
| [任务](https://learn.microsoft.com/en-us/graph/api/resources/todotask?view=graph-rest-1.0) | 每项任务都需要 `id`、`title` 和 `status`。 |
| [步骤](https://learn.microsoft.com/en-us/graph/api/resources/checklistitem?view=graph-rest-1.0)和[附件](https://learn.microsoft.com/en-us/graph/api/resources/taskfileattachment?view=graph-rest-1.0) | 分别放在所属任务的 `checklistItems` 和 `attachments` 数组中。 |

## 两种方式能迁移哪些内容

登录和文件导入采用同一套规则。确认前先核对预览中的警告，尤其是时区不明确的时间和没能下载的附件。

| Microsoft To Do 字段 | 导入结果 |
| --- | --- |
| 列表、任务、步骤、附件的 `id` | 来源和所属层级决定记录的标识。名称相同、ID 不同的任务会分别保留。 |
| `title`、`status`、`importance` | 保留任务名。`completed` 的任务在“已完成”里，`high` 的任务带星标。 |
| `createdDateTime`、`dueDateTime` | 缺少有效创建时间时，用导入时间代替。截止日期取原字段的日期部分。 |
| `isReminderOn`、`reminderDateTime` | 提醒时间可用 UTC、明确的时差、IANA 或 Windows 时区名。无法确定时间的提醒会跳过，预览中会说明。 |
| `body.content`、`checklistItems` | 保留文本、步骤顺序和勾选状态。HTML 按普通文本显示。 |
| `attachments` | 从 `name` 和 Base64 编码的 `contentBytes` 读取附件。有大小记录时会核对，每个文件最多 25 MiB。 |
| `completedDateTime` | 已完成任务的详情按本机时间显示“完成于”。支持 UTC、明确时差和能确定唯一时刻的时区名。时间缺失或有歧义时，预览会提醒，详情只显示创建时间。 |
| 重复规则、分类、链接、开始时间 | 保留原始字段，暂时无法使用这些功能。共享列表会成为个人列表。 |

## 确认前后

关闭预览不会向空间写入任务。点“确认导入”时，在线导入直接使用预览时读到的数据，文件导入会重读本地文件。如果源数据或待新增项目有变，请重新预览。确认成功后，列表、任务和待同步操作会一起写入 SQLite。

在同一空间，Dayplify 按 Microsoft 列表 ID 查找列表，再用列表 ID 和任务 ID 一起查找任务。从在线导入改用文件导入，识别方式也一样。

| 导入结果 | 原因与处理方式 |
| --- | --- |
| 已导入的任务没有更新 | 再次导入会保留本地编辑和删除状态，只添加新记录或[补存源资料](#源资料和旧版本)。已有任务的步骤和附件保持原样。 |
| “已跳过的列表和任务”里有新任务 | 如果目标列表已删除，列表里的新任务也会跳过。先在“最近删除”里恢复列表，再导入一次。 |
| 有两项任务同名 | 核对两者的 ID 和所属列表。任务在 Microsoft To Do 里换过列表后，可能会被当作新任务。 |

## 源资料和旧版本

旧版导入的列表可能只有任务内容。要补存源资料，请回到当时的空间，重新选择同样的列表或文件。“补存源资料”统计这次可以补齐的列表和任务总数。已经保存过源资料的项目会跳过。

任务仍为已完成、但缺少完成时间时，确认后可以补上源记录里有效的时间。取消完成后“完成于”会隐藏，再次完成时会记录新的时间。

Dayplify 为每项任务单独保存导入记录。收到的列表、任务、步骤和附件资料包括源 ID、原始日期和时区、修改时间以及扩展字段。附件内容另存为文件。Microsoft 未返回的字段以及跳过或未能读取的文件无法补存。大段源资料会拆分存进 `files` 目录，备份时请连同数据库一起复制。

使用本机空间时，这些内容留在当前设备。账号空间会把源资料随任务一起同步，旧版读不了这些记录。**导入前请先更新服务端和同一账号下的所有客户端。**

## Windows 附件读取

预览提示附件缺失时，请保留当前窗口。可直接从本机补齐文件，无需额外授权。

| 附件来源 | 预览操作 |
| --- | --- |
| 已下载到这台电脑上的 Microsoft To Do | [从本机 Microsoft To Do 批量补齐](#从本机补齐) |
| 已经保存到磁盘 | [从本机补选附件…](#从本机补齐) |
| 需要再向 Microsoft 请求一次 | [授权并重试读取附件…](#授权并重试) |

### 从本机补齐

**按任务自动匹配。** 在这台电脑上打开 Microsoft To Do，同步任务并下载附件。回到预览点“从本机 Microsoft To Do 批量补齐”。这时 Dayplify 才会以只读方式查询缓存，比对列表 ID、任务 ID 和任务版本。如果某项任务的附件还没下载完，这项任务会留在待处理列表里。等文件下载完再试即可。这个功能在 Windows 版 Microsoft To Do 2.182 上验证过，其他版本的缓存格式可能有变化。

**手动选文件。** 在 Microsoft To Do 中右键点附件，选“另存为”。回到预览，选中相应列表和任务，点“从本机补选附件…”，一次选齐这项任务的所有文件。核对文件名和更新后的数量。

如果仍有任务缺少附件，必须勾选同意跳过这些附件，才能确认导入。确认后再导入同一批任务不会补齐文件。

### 授权并重试

只有在 Windows 的预览窗口里主动点“授权并重试读取附件…”，Dayplify 才会请求 [`Tasks.ReadWrite`](https://learn.microsoft.com/zh-cn/graph/permissions-reference#tasksreadwrite)。这项权限允许应用读取、修改和删除任务。Dayplify 核对账号与预览一致后，仅用 GET 请求补读缺失的附件列表和文件内容，保留原有预览。关闭应用后授权依旧有效。个人账号可在[应用权限管理页](https://account.live.com/consent/Manage)撤销授权。

如果授权或下载失败，仍可以用[本机文件](#从本机补齐)。遇到长时间等待、反复授权或大小不符时，可以按下表判断原因。

| 现象 | Windows 客户端如何处理 |
| --- | --- |
| 读取步骤或附件时暂停 | 各任务的查询和同一任务的多个下载共用 4 个并发请求名额。Microsoft 要求稍后重试时，新请求一起等待。结果按原顺序导入。 |
| 服务器返回 HTTP 401 | 尝试为同一账号刷新令牌，重试当前请求。连续授权失败会限制刷新频率。仍然被拒绝时，预览会列出受影响的任务和标记有附件的任务数。 |
| 实际文件与报告大小不符 | 比对附件详情的 `contentBytes` 和 [`/$value` 原始文件](https://learn.microsoft.com/zh-cn/graph/api/taskfileattachment-get?view=graph-rest-1.0)。只有二者一致才按实际字节数保存，在 JSON 的 `graphReportedSize` 中保留原报告值。 |

## Windows 导入日志

读取结束后，原窗口会切换到“核对导入内容”。如果窗口提前关闭或导入出错，从设置页发起的导入可以先看导入选项下方的提示。

在资源管理器中打开 `%LOCALAPPDATA%\Dayplify` 下的 `import.log`。登录和文件导入都写入这个文件。查找同一个 `run` 值的最后几行，先看有没有 `committed=true`，再判断是否需要重试。

| 日志内容 | 进展 |
| --- | --- |
| `stage=download` | 正在读取任务、步骤或附件。可以核对进度、最近请求的资源类型、HTTP 状态和重试次数。 |
| `stage=preview result=failed` | 生成预览失败，任务尚未保存。对照 `code` 和界面提示排查。 |
| `stage=review dialog=loaded` | 已打开确认页。 |
| `stage=review attachment_retry=complete` | 在线补读结束。`tasks` 和 `files` 分别是成功处理的任务数和附件数。 |
| `stage=review export=saved` | 已保存 JSON，仍需确认才会写入空间。 |
| `result=dismissed` | 窗口在确认前关闭。 |
| `stage=refresh committed=true` | 任务已写入数据库，即使之后刷新界面出错也已保存。 |

日志仅保留在本机，省略账号、令牌、请求网址、列表和任务内容、附件名及文件路径。达到 512 KiB 后，下次写入时会把旧日志移到 `import.log.1`，只留一份旧文件。

## 客户端 ID 和回调地址

内置应用的公开客户端 ID 为 `74cd0121-aefb-4b96-96b5-5d41fb95eea9`。同一项应用注册有两个回调地址。

| 客户端 | 重定向 URI | 使用的 ID |
| --- | --- | --- |
| Windows | `http://localhost` | 默认用内置 ID，也可以指定自己的 ID。 |
| Android、iPhone、iPad 和 Mac | `msauth.com.wxriw.dayplify://auth` | 固定使用内置 ID。 |

**只填写公开的“应用程序（客户端）ID”。** 无需创建客户端密钥。请勿把密钥、授权码或访问令牌填入 ID 输入框或保存到项目文件。

在 Windows 上需要自定义 ID 时，先确认自己有相应 Microsoft Entra 租户的应用注册权限。

1. 在 [Microsoft Entra 管理中心](https://entra.microsoft.com/)打开“应用注册”，点“新注册”，名称填 Dayplify。按[微软的注册说明](https://learn.microsoft.com/zh-cn/graph/auth-register-app-v2)选择同时支持任何组织目录中的账号和个人 Microsoft 账号的选项。
2. 在“身份验证”里添加“移动和桌面应用程序”平台，把[系统浏览器重定向 URI](https://learn.microsoft.com/zh-cn/entra/msal/dotnet/acquiring-tokens/using-web-browsers) 设为 `http://localhost`。
3. 打开“API 权限”，在 Microsoft Graph 的“委托的权限”中添加 `Tasks.Read`。回到“概述”复制“应用程序（客户端）ID”。
4. 在 Dayplify 的 Microsoft 登录窗口中展开“配置应用程序 ID”，粘贴刚才复制的 ID。登录成功后，应用会把它记在 `%LOCALAPPDATA%\Dayplify\microsoft-todo-client-id.txt`。

启动前也可以设置 `DAYPLIFY_MICROSOFT_CLIENT_ID`。登录窗口依次检查环境变量、本机文件和发行包，取第一个有效的 ID 作为默认值。

开发者要在 Windows 发行包中指定 ID，可在仓库根目录执行下面的命令，将 `<GUID>` 换成公开的客户端 ID。

```powershell
.\scripts\build-windows.ps1 -MicrosoftTodoClientId '<GUID>' -Zip
```
