# Dayplify 界面术语表

[English editing notes](#editing-ui-text)

本表列出 Dayplify 各平台的中英文界面用语及对应的资源键。修改文案时请同时核对两种语言，新增共用表达后补充对应条目。提交前的检查步骤见[贡献指南](CONTRIBUTING.md)。

## 术语表说明

每一行先列出中文和英文，再列出四个平台的资源键。一个单元格中有多个键时，用 `<br>` 分隔。`-` 表示这一行不检查该平台。Web 键默认指任务页，`account.` 指个人中心，`admin.` 指管理页。

表中的 `{0}` 和 `{1}` 标明参数位置，`\n` 表示换行。资源文件仍使用各自的格式符。Android 的 `plurals/名称.one` 和 `.other` 分别对应英文单数和复数，中文都使用 `other`。

## 界面用语约定

- [导航和列表](#导航和列表navigation-and-lists)中的“任务”指默认收件箱。用户可以另建“列表”。“全部”用于侧栏，空状态标题和网页标签可以用“所有任务”。
- [任务操作](#任务和操作tasks-and-actions)需要写清实际影响。移出“我的一天”只改变当天视图。解散组后列表还在。删除列表会隐藏任务，30 天内恢复列表可以找回。
- [账号和导入](#账号同步和导入accounts-sync-and-import)里的“本机空间”只在这台设备上保存任务。“离线”描述网络状态，账号空间离线期间的修改仍可同步。只有涉及备份、路径和数据库文件时才需要说“资料库”。
- [同步状态](#空间和同步状态workspaces-and-sync-status)在第一次同步成功前显示“等待同步”。待同步总数已经包括待核对和缺少附件的修改。导入结果分开统计新增列表、新增任务和补存的源资料。目标列表已删除时，新任务也会计入跳过数。
- [编辑冲突](#编辑冲突conflicting-edits)的提示要区分草稿与已保存的内容。恢复任务只能找回已保存的修改。[网页会话](#网页登录和会话web-sign-in-and-sessions)的提示要说清楚在哪个页面重新登录。

按钮名称可以简短，读屏提示还要说清楚动作和目标。例如“新建组”的操作提示为“创建新组”。Apple 菜单沿用系统大小写和系统生成的空状态。搜索范围、权限、快捷键和移动端短提示按平台实际行为写。

### 分隔符和标签

- **简体中文用中文标点。** 按钮名和列表名用双引号，如“我的一天”。引号内再引用时用单引号。问句用全角问号，补充说明用全角括号，如“搜索任务（Ctrl + F）”。数字范围写作“3 至 32 位”。命令、网址、文件名和用户输入保留原样。
- **状态和操作分开写。** 可以写“上次同步 12:30”或“暂时离线，稍后重试”。把“登录或注册”放在操作入口，避免用间隔号 `·` 把它接在保存状态后面。每种语言用完整的格式串，允许语序不同。
- **数量跟随对象。** 短标题用“我的一天（5）”或独立计数徽标。导入结果用完整句子或分行统计，保留数量为零的项目和单独补存源资料的情况。
- **任务标题下的属性不加标签底色。** 各端沿用 Microsoft To Do 对应平台的排法。图标和对应文字算一项，只有同一行相邻的可见项之间才有圆点。圆点只作装饰，不写进翻译，也不增加焦点或读屏内容。独立的分类和筛选项仍可用标签。
  - **Windows** 保持单行，用独立文本元素显示 `∙`（U+2219）。空间不足时先截短列表名，优先保留截止日期。省略号前不留圆点。
  - **Android** 依次显示列表名、步骤进度、日历图标和短日期，末尾将提醒、附件和备注图标合为一组。组间画直径 2 dp 的圆点，左右各留 4 dp。图标组内不加点。
  - **iOS、iPadOS 和 macOS** 用独立的 `・`（U+30FB）分隔属性。iPhone 和 iPad 只显示提醒铃铛，Mac 另显示提醒时间。读屏均保留提醒时间。
  - **网页** 用 CSS 伪元素画圆点。列表、我的一天、日期和备注各自成组。保留高亮和逾期文字颜色，并为任务按钮提供完整的属性说明。
- **检查换行和可读性。** Android、Apple 和网页端按整项换行，行首和行尾都不留圆点。检查无属性、单项、长列表名、大字号、选中及逾期状态，兼顾深浅主题。
- **读屏名称写清动作和对象。** 例如“完成‘提交报告’”。状态和完整的属性说明可单独提供给读屏软件。保留用户输入的原文，包括姓名和任务标题中的间隔号。
- **少数紧凑信息可以保留间隔号。** 应用名和页面标题或标语、版本和平台、附件大小和类型可以用一个两侧带空格的间隔号 `·`（U+00B7）。文档页首的一组导航链接也可以用间隔号分开。新增例外时，在[自动检查](../scripts/test-ui-copy.ps1)里限定具体文件和用途，并说明原因。

从仓库根目录运行 `pwsh -NoProfile -File scripts/test-localization.ps1`。[检查脚本](../scripts/test-localization.ps1)会核对用词、参数、中文标点、间隔号和任务行圆点。结构检查和 CI 也会运行这个脚本。其他维护说明见[文档目录](README.md)。

## Editing UI text

Use curly double quotes in Simplified Chinese and single quotes for nested quotations. Use full-width question marks and parentheses. Write ranges as “3 至 32”. Preserve commands, URLs, filenames and user input exactly as entered.

Keep status messages and actions separate. Use parentheses or a badge for counts. Categories and filters may use tags. Give screen readers the action, target and full details. Preserve user-entered text verbatim.

Keep task attributes below the title free of tag backgrounds. Keep icons with their labels. Draw a decorative dot only between visible items on the same line. Exclude dots from translations, focus order and screen reader text.

- **Windows** keeps a single line with a separate U+2219 glyph. Shorten long list names before hiding due dates. Omit the dot before an ellipsis.
- **Android** shows the list, step progress, a calendar with a short date, then one group of reminder, attachment and note icons. Draw a 2 dp circle with 4 dp on each side between groups.
- **iOS, iPadOS and macOS** use a separate U+30FB glyph. Show a bell on iPhone and iPad and include the reminder time on Mac. VoiceOver gets the time on all three.
- **Web** draws dots with CSS between the list, My Day, date and notes. Keep the highlight and overdue text colors. Give the task button a full accessible description.

On Android, Apple devices and the web, wrap whole attributes. Check empty and single-item rows, long names, large text, selection and overdue dates in light and dark themes.

Reserve a single spaced middle dot for a brand and page title or tagline, a version and platform, or a file size and type. Navigation links at the top of a documentation page may also use this separator. The [copy check](../scripts/test-ui-copy.ps1) covers source strings as well as translation files. Document any new exception there and limit it to the specific use.

Search for the label in either language. Each row pairs the text with resource keys for four platforms. Separate multiple keys with `<br>` and use `-` where the row does not constrain a platform. Web keys refer to the task page unless prefixed with `account.` or `admin.`.

Use **Tasks** for the default inbox, **All** in the sidebar and **All tasks** in headings or web labels. Removing an item from **My Day** changes that day’s view. Ungrouping keeps the lists. Deleting a list hides its tasks until the list is restored within 30 days.

**Local workspace** describes where the data lives. An account can be offline and sync later. Show **Waiting to sync** until the first successful sync. The pending total includes changes that need verification or files. Count new lists, tasks and source records separately. Skipped items include new tasks blocked by a deleted list. Restoring an item recovers only saved edits.

Keep labels consistent across devices where the action is the same. Describe the action and its target in accessibility hints. Preserve Apple menu capitalization and system messages. Match search scope, permissions and shortcuts to the platform.

Keep each platform’s native placeholders in its resource files. The tables use `{0}` and `{1}` for positions and `\n` for a line break. Android checks English `.one` and `.other` against the same Chinese `other` form. Run `pwsh -NoProfile -File scripts/test-localization.ps1` after editing. It compares parameters by position, allows Apple menu capitalization and ignores line breaks after Chinese commas in Windows hints.

## 导航和列表（Navigation and lists）

| 简体中文 | English | Windows | Android | Apple | Web |
| --- | --- | --- | --- | --- | --- |
| 我的一天 | My Day | MyDay | today | My Day | today |
| 重要 | Important | Important | important | Important | star |
| 计划内 | Planned | Planned | planned | Planned | planned |
| 全部 | All | All | all_tasks | All | all |
| 已完成 | Completed | Completed | completed_label | Completed | done |
| 任务 | Tasks | Tasks | inbox | Tasks | inbox |
| 最近删除 | Recently Deleted | RecentlyDeleted | recently_deleted | Recently Deleted | trash |
| 所有任务 | All tasks | AllTasks | all_tasks_title | All tasks | pageTitle |
| 列表 | List | List | list | List | list |
| 我的列表 | My lists | - | my_lists | My Lists | lists |
| 新建列表 | New list | NewList | new_list | New List | newList |
| 列表名称 | List name | ListName | list_name | List name | listTitle |
| 重命名列表 | Rename list | RenameList | rename_list | Rename List | - |
| 删除列表 | Delete list | DeleteList | delete_list | Delete List<br>Delete List and Tasks | - |
| 新建组 | New group | NewGroup | new_group | New Group | newGroup |
| 创建新组 | Create a new group | NewGroupTip | - | Create a new group | newGroupTip |
| 组名 | Group name | GroupName | group_name | Group name | groupTitle |
| 重命名组 | Rename group | RenameGroup | rename_group | Rename Group | - |
| 在组中新建列表 | New list in group | AddListToGroup | new_list_in_group | New List in Group | - |
| 在“{0}”中新建列表 | New list in “{0}” | - | - | - | newListInGroup |
| 编辑组“{0}” | Edit group “{0}” | - | - | - | editNamedGroup |
| 移动到组 | Move to group | MoveToGroup | move_to_group | Move to Group | - |
| 移出组 | Remove from group | RemoveFromGroup | - | Remove from Group | - |
| 不分组 | No group | - | no_group | - | noGroup |
| 解散组 | Ungroup lists | Ungroup | ungroup | Ungroup | ungroup |
| 搜索 | Search | Search | search_label | - | - |
| 搜索任务 | Search tasks | - | search | Search tasks | search |
| 搜索结果 | Search results | - | - | Search Results | results |
| 建议 | Suggestions | Suggestions | suggestions | Suggestions | - |
| 显示建议 | Show suggestions | ShowSuggestions | see_suggestions | Choose tasks for today from other lists | - |
| 更多选项 | More options | MoreOptions | more | More | - |
| 排序 | Sort | Sort | sort<br>sort_by | Sort by | - |
| 最近添加 | Recently added | RecentlyAdded | date_created | Date added | - |
| 按重要程度 | Importance | Importance | importance | Importance | - |
| 按截止日期 | Due date | DueDate | sort_due_date | Sort by due date | - |
| 按名称 | Name | Name | task_name | Title | - |

## 任务和操作（Tasks and actions）

| 简体中文 | English | Windows | Android | Apple | Web |
| --- | --- | --- | --- | --- | --- |
| 添加任务 | Add a task | AddATask | add_task | Add a task | newTask |
| 添加一个今天到期的任务 | Add a task due today | AddATaskDueToday | add_task_due_today | Add a task due today | newTaskDueToday |
| 任务名称 | Task name | TaskName | task_title | Task name | title |
| 所在列表 | List | ContainingList | list_label | Containing list | containingList |
| 任务详情 | Task details | - | task_details | Task Details | task |
| 标记为已完成 | Mark as completed | MarkAsCompleted | task_step_done | Mark as completed | - |
| 标记为未完成 | Mark as incomplete | MarkAsIncomplete | mark_as_incomplete | Mark as incomplete | - |
| 将“{0}”标记为未完成 | Mark “{0}” as incomplete | - | - | - | reopen |
| “{0}”的重要标记 | Important flag for “{0}” | - | - | - | importantFlag |
| 标记为重要 | Mark as important | MarkAsImportant | mark_as_important | Mark as important | markImportant |
| 删除重要标记 | Remove from Important | RemoveFromImportant | remove_importance | Remove importance | removeImportant |
| 添加到“我的一天” | Add to My Day | AddToMyDay | add_to_my_day | Add to My Day<br>Include in My Day | - |
| 已添加到“我的一天” | Added to My Day | AddedToMyDay | added_to_my_day | - | - |
| 从“我的一天”中删除 | Remove from My Day | RemoveFromMyDay | - | Remove from My Day | - |
| 向“我的一天”添加任务 | Add task to My Day | AddDayTip | add_day_tip | - | addDayTip |
| 从“我的一天”中删除任务 | Remove task from My Day | RemoveDayTip | remove_day_tip | - | removeDayTip |
| 截止日期 | Due date | - | due_date | Due date | due |
| 添加截止日期 | Add due date | AddDueDate | set_due_date | - | - |
| 删除截止日期 | Remove due date | RemoveDueDate | remove_date | Remove date | - |
| {0}到期 | Due {0} | WhenDue | due_on | - | dueOn |
| 创建于 {0} | Created on {0} | CreatedOn | created_on | Created %@ | - |
| 完成于 {0} | Completed on {0} | CompletedOn | completed_on | Completed %@ | - |
| 提醒我 | Remind me | RemindMe | remind_me | Remind me | - |
| 删除提醒 | Remove reminder | RemoveReminder | remove_reminder | - | - |
| 该时间在当前时区不存在，请重新选择。 | This time doesn’t exist in your time zone. Choose another time. | InvalidLocalTime | invalid_local_time | - | - |
| 今天 | Today | Today | day_today | Today | dueToday |
| 明天 | Tomorrow | Tomorrow | tomorrow | Tomorrow | - |
| 昨天 | Yesterday | Yesterday | yesterday | Yesterday | - |
| 备注 | Notes | Notes | - | Notes | notes |
| 添加备注 | Add a note | AddANote | add_a_note | Add a note | - |
| 添加步骤 | Add step | AddStep | add_step | Add step | - |
| 下一步 | Next step | NextStep | next_step | Next step | - |
| 完成步骤。 | Complete step. | CompleteStepTip | complete_step_tip | Complete step | - |
| 将步骤标记为未完成。 | Mark step as not completed. | UncompleteStepTip | uncomplete_step_tip | Mark step as incomplete | - |
| 重命名步骤 | Rename step | RenameStep | - | Rename | - |
| 删除步骤 | Delete step | DeleteStep | delete_step | Remove Step | - |
| 添加文件 | Add file | AddFile | add_attachment | Add Attachment | - |
| 删除文件 | Delete file | DeleteFile | remove_attachment | Remove Attachment | - |
| 你确定要删除这个文件吗？\n{0} | Are you sure you want to delete this file?\n{0} | DeleteFilePrompt | delete_file_prompt | - | - |
| 保留的版本 | Earlier versions | EarlierVersions | - | Earlier versions | - |
| 删除任务 | Delete task | DeleteTask | delete_task | Delete Task | - |
| 删除 | Delete | Delete | delete<br>remove | Delete | delete |
| 删除“{0}”后，列表中的任务会一起隐藏。30 天内从“最近删除”恢复列表即可找回这些任务。 | Deleting “{0}” will hide its tasks. Restore the list from Recently Deleted within 30 days to get them back. | DeleteListPrompt | delete_list_message | You can restore “%@” from Recently Deleted for 30 days. | deleteListHint |
| 恢复 | Restore | Restore | restore | Restore | restore |
| 恢复“{0}” | Restore “{0}” | - | - | - | restoreNamed |
| 请先恢复所属列表 | Restore the list first | - | - | Restore the list first | restoreList |
| 取消 | Cancel | Cancel | cancel | Cancel | cancel<br>account.cancel<br>admin.cancel |
| 完成 | Done | Done | - | - | - |
| 保存 | Save | - | save | Save | save |
| 关闭 | Close | - | microsoft_close | Close | close<br>admin.close |

## 空状态（Empty states）

| 简体中文 | English | Windows | Android | Apple | Web |
| --- | --- | --- | --- | --- | --- |
| 专注于你的一天 | Focus on your day | MyDayWelcome | focus_on_your_day | Focus on your day | emptyToday |
| 使用“我的一天”完成任务，这是一个每天都会刷新的列表。 | Get things done with My Day, a list that refreshes every day. | MyDayHint | get_things_done_with_my_day | Get things done with My Day, a list that refreshes every day. | emptyTodayHint |
| 重要任务 | Important tasks | ImportantTasks | important_tasks | Important tasks | emptyStar |
| 尝试为一些任务加星标，以便在此处查看它们。 | Try starring some tasks to see them here. | ImportantHint | star_tasks_to_see_them_here | Try starring some tasks to see them here. | emptyStarHint |
| 计划的任务 | Planned tasks | PlannedTasks | planned_tasks | Planned tasks | emptyPlanned |
| 此处显示带有截止日期或提醒的任务。 | Tasks with due dates or reminders show up here. | PlannedHint | tasks_with_due_dates_or_reminders | Tasks with due dates or reminders show up here. | emptyPlannedHint |
| 所有未完成的任务都会显示在此处。 | All your incomplete tasks show up here. | AllTasksHint | all_tasks_hint | All your incomplete tasks show up here. | emptyAllHint |
| 已完成任务 | Completed tasks | CompletedTasks | completed_tasks | Completed tasks | emptyDone |
| 所有已完成的任务都会显示在此处。 | All your completed tasks show up here. | CompletedHint | all_your_completed_tasks_show_up | All your completed tasks show up here. | emptyDoneHint |
| 未排序的任务 | Unsorted tasks | UnsortedTasks | unsorted_tasks | Unsorted tasks | emptyInbox |
| 未包含在你所创建的任何列表中的任务会在此处显示。 | Tasks show up here if they aren’t part of any lists you’ve created. | UnsortedHint | unsorted_tasks_hint | Tasks show up here if they aren’t part of any lists you’ve created. | emptyInboxHint |
| 最近没有删除的内容 | No recently deleted items | NoRecentlyDeletedItems | no_recently_deleted_items | No recently deleted items | emptyTrash |
| 删除后 30 天内可以恢复 | Recover items for up to 30 days | Retention | restore_items_deleted_in_the_past | - | retention |
| 删除后 30 天内可以恢复。 | You can restore items for up to 30 days. | RetentionHint | deleted_tasks_and_lists_are_kept | You can restore deleted tasks and lists for 30 days. | emptyTrashHint |
| 列表为空 | This list is empty | - | this_list_is_empty | This list is empty | empty |
| 无搜索结果 | No search results | NoSearchResults | no_tasks_found | No tasks found | nothing |
| 似乎尚无建议。此处将显示过去未完成的任务及其他任务，可利用它们快速进行日程计划。 | Looks like there are no suggestions yet. Incomplete tasks from the past, and more, show up here so you can quickly plan your day. | NoSuggestions | no_suggestions | No incomplete tasks in other lists. | - |

## 账号、同步和导入（Accounts, sync and import）

| 简体中文 | English | Windows | Android | Apple | Web |
| --- | --- | --- | --- | --- | --- |
| 设置 | Settings | Settings | settings | Settings | - |
| 账号与同步 | Accounts and sync | SyncSettings | accounts_and_sync | Accounts & Sync | - |
| 管理帐户 | Manage account | ManageAccountTip | manage_account | Manage account | - |
| 本机空间 | Local workspace | LocalWorkspace | offline_workspace | Offline workspace | - |
| 仅保存在本机 | On this device only | - | on_this_device_only | On this device only | - |
| 仅保存在本机 | Stored on this PC | LocalOnly | - | - | - |
| 添加账号 | Add an account | AddAccount | add_account | Add Account | - |
| 用户名 | Username | Username | username | Username | username<br>account.username<br>admin.username |
| 密码 | Password | Password | password | Password | password<br>account.password |
| 确认密码 | Confirm password | ConfirmPassword | confirm_password | - | admin.repeat |
| 两次输入的密码不一致。 | The passwords don’t match. | PasswordMismatch | password_mismatch | - | admin.mismatch |
| 用户名限 3 至 32 位，可使用英文字母、数字、点、下划线和连字符。密码需 8 至 128 个字符。请确认服务器已开放注册。 | Use 3–32 letters (A–Z), digits, dots, underscores or hyphens for your username. Choose a password of 8–128 characters. Registration must be enabled on the server. | RegistrationHint | registration_rules | - | - |
| 新密码 | New password | - | - | - | account.newPassword<br>admin.newPassword |
| 服务器地址 | Server address | ServerAddress | server_address | Server address | - |
| 登录 | Sign in | SignIn | sign_in | Sign In | enter<br>account.enter |
| 注册 | Register | Register | register | Register | - |
| 重新登录 | Sign in again | SignInAgain | microsoft_sign_in_again | Sign In Again | - |
| 退出登录 | Sign out | SignOut | sign_out | Sign Out | logout<br>account.logout<br>account.revoke<br>admin.logout |
| 要退出账号“{0}”吗？ | Sign out of {0}? | SignOutPrompt | sign_out_title | Sign out of %@? | - |
| 登录记录与安全 | Sign-in history and security | SignInSecurity | sign_in_security | Sign-in History and Security | account<br>account.security |
| 立即同步 | Sync now | SyncNow | sync_now | Sync Now | - |
| 正在同步… | Syncing… | Syncing | syncing | Syncing… | - |
| 已同步 | Synced | - | synced | Synced | - |
| 刷新 | Refresh | - | - | - | refresh<br>account.refresh<br>admin.refresh |
| 本机提醒 | Local reminders | - | local_reminders | Local Reminders | - |
| 复制版本信息 | Copy version info | CopyVersion | copy_version_info | Copy Version Info | - |
| 已复制版本信息 | Version info copied | VersionCopied | version_copied | Copied | - |
| 无法复制版本信息，请重试。 | Couldn’t copy version info. Try again. | CopyVersionFailed | - | Could not copy version info. | - |
| 从 To Do 导入 | Import from To Do | ImportData | - | Import from To Do | - |
| 选择 Graph JSON 文件，预览后再导入。 | Preview a Graph JSON file before importing. | ImportHint | preview_a_prepared_graph_json_file | - | - |
| 登录 Microsoft 账号 | Sign in with Microsoft | GraphSignIn | microsoft_sign_in | Sign in with Microsoft | - |
| 授权成功 | Access granted | GraphWebSuccess | microsoft_access_granted | Access granted | - |
| 授权未完成 | Sign-in incomplete | GraphWebIncomplete | microsoft_incomplete | Sign-in incomplete | - |
| 选择列表 | Choose lists | - | microsoft_choose_action | Choose Lists | - |
| 正在读取列表… | Reading lists… | GraphLoadingLists | microsoft_reading_lists | Reading Microsoft To Do lists… | - |
| 此账号中没有可导入的列表。 | There are no lists to import from this account. | GraphNoLists | microsoft_empty | No Microsoft To Do lists were found. | - |
| 选择要导入的列表 | Choose lists to import | GraphChoose | microsoft_choose_lists | Microsoft To Do Lists | - |
| 全选（已选 {0}/{1}） | Select all ({0} of {1} selected) | GraphSelectAll | microsoft_select_all | Select All (%@ of %@) | - |
| 包含附件 | Include attachments | GraphIncludeFiles | microsoft_include_attachments | Include Attachments | - |
| 跳过附件后，再次导入不会补齐已导入任务的附件。 | Importing these tasks again won’t add attachments you skip now. | GraphSkipFiles | microsoft_no_backfill | Importing these tasks again won’t add skipped attachments. | - |
| 预览导入 | Preview import | GraphPreview | microsoft_preview | Preview Import | - |
| 另存为 JSON… | Save as JSON… | GraphExport | microsoft_save_json | Save as JSON… | - |
| 正在保存 JSON 文件… | Saving JSON file… | GraphExportSaving | microsoft_saving_json | - | - |
| 导入预览 | Import preview | - | import_preview | Import Preview | - |
| 新增列表 | New lists | - | new_lists | New lists | - |
| 新增任务 | New tasks | - | new_tasks | New tasks | - |
| 确认导入 | Confirm import | ConfirmImport | confirm_import | Confirm Import | - |

## 平台专用提示（Platform-specific prompts）

| 简体中文 | English | Windows | Android | Apple | Web |
| --- | --- | --- | --- | --- | --- |
| 你想查找什么内容？可在任务、步骤和笔记内搜索 | What would you like to find? You can search within tasks, steps, and notes. | SearchHint | - | - | - |
| {0}（{1}） | {0} ({1}) | LabelWithDetail | - | - | - |
| 搜索任务、步骤和备注 | Search tasks, steps, and notes | - | search_tasks_steps_and_notes | Search tasks, notes, and steps | - |
| 撤消 | Undo | Undo | - | - | - |
| 想知道你的任务在哪里吗？ | Wondering where your tasks are? | MyDayCatchUp | - | - | - |
| 建议窗格中会显示上次在“我的一天”中未完成的任何任务。 | Any tasks you didn’t complete in My Day last time show up in the suggestions pane. | MyDayCatchUpHint | - | - | - |

## 列表、任务和读屏（Lists, tasks and accessibility）

| 简体中文 | English | Windows | Android | Apple | Web |
| --- | --- | --- | --- | --- | --- |
| 创建 | Create | - | create | Create | - |
| 添加 | Add | - | - | Add | add |
| 完成任务 | Complete task | CompleteTask | - | Complete Task | - |
| 已完成  {0} | Completed  {0} | CompletedCount | completed_count | Completed  %@ | - |
| 已完成（{0}） | Completed ({0}) | - | - | - | completedCount |
| 我的一天（{0}） | My Day ({0}) | - | widget_title | My Day (%@) | - |
| 完成“{0}” | Complete “{0}” | - | complete_named_task | Complete “%@” | complete |
| 步骤 | Steps | - | steps | Steps | - |
| 保存步骤 | Save step | - | save_step | Save Step | - |
| 继续编辑 | Keep editing | KeepEditing | - | Keep Editing | - |
| 放入编辑框 | Use this version | UseThisVersion | use_this_version | - | - |
| 放弃更改 | Discard changes | - | discard_changes | Discard Changes | - |
| 请输入任务名称。 | Enter a task name. | - | enter_a_task_title | Enter a task name. | - |
| 任务提醒“{0}” | Reminder for “{0}” | ReminderTitle | - | - | - |
| {0} 提醒 | Reminder: {0} | ReminderFor | reminder_at | - | - |
| 请选择未来的提醒时间。 | Choose a future reminder time. | - | choose_a_future_time | Choose a future reminder time. | - |
| 今天没有待办任务 | No tasks for today | - | no_tasks_for_today | No tasks for today | - |
| 换个关键词再试试。 | Try another search. | - | try_another_search | Try another search. | - |
| 解散这个组？ | Ungroup lists? | - | ungroup_question | Ungroup lists? | ungroupQuestion |
| 解散“{0}”后，组内的列表和任务都会保留。 | All lists and tasks in “{0}” will be kept. | - | ungroup_message | - | - |
| 删除列表？ | Delete list? | - | delete_list_label | Delete list? | deleteList |
| 删除任务？ | Delete task? | - | delete_task_label | Delete this task and discard unsaved changes? | deleteTask |
| 任务将移至“最近删除”，30 天内可以恢复。未保存的编辑会丢失。 | You can restore this task from Recently Deleted for 30 days. Unsaved edits will be lost. | - | you_can_restore_this_task_from | You can restore this task from Recently Deleted for 30 days. Unsaved edits will be lost. | deleteHint |
| 任务将移至“最近删除”，30 天内可以恢复。 | You can restore this task from Recently Deleted for 30 days. | - | - | You can restore this task from Recently Deleted for 30 days. | - |
| 任务暂不可用 | Task unavailable | - | - | Task removed | - |
| 请先复制未保存的修改。如果任务或所属列表已删除，请从“最近删除”恢复相应项目。 | Copy any unsaved edits. If the task or its list was deleted, restore it from Recently Deleted. | - | - | Copy your unsaved changes or restore the task from Recently Deleted. | - |
| 任务或所属列表已删除。你可以在关闭前复制草稿，也可以在其他设备上恢复已删除的项目后继续编辑。 | This task or its list was deleted. Copy your draft before closing, or restore the item on another device to continue editing. | - | deleted_task_draft | - | - |

## 编辑冲突（Conflicting edits）

| 简体中文 | English | Windows | Android | Apple | Web |
| --- | --- | --- | --- | --- | --- |
| 此列表在编辑时已更新。请先复制要保留的修改，重新打开列表后再试。 | This list changed while you were editing. Copy any edits you want to keep, reopen the list and try again. | - | list_changed_while_editing | - | - |
| 此组在编辑时已更新。请先复制要保留的修改，重新打开组后再试。 | This group changed while you were editing. Copy any edits you want to keep, reopen the group and try again. | - | group_changed_while_editing | - | - |
| 此列表已重命名。请重新打开列表后再试。 | This list was renamed. Reopen the list and try again. | - | list_renamed | - | - |
| 此组已重命名。请重新打开组后再试。 | This group was renamed. Reopen the group and try again. | - | group_renamed | - | - |
| 任务或所属列表已变更。请先复制要保留的修改，关闭编辑框后点击“刷新”。 | This task or its list has changed. Copy any edits you want to keep, close the editor and select Refresh. | - | - | - | taskConflict |
| 列表或所属组已变更。请先复制要保留的修改，关闭编辑框后点击“刷新”。 | This list or its group has changed. Copy any edits you want to keep, close the editor and select Refresh. | - | - | - | listConflict |
| 此组已变更。请先复制要保留的修改，关闭编辑框后点击“刷新”。 | This group has changed. Copy any edits you want to keep, close the editor and select Refresh. | - | - | - | groupConflict |
| 此项已变更，请点击“刷新”查看最新内容。 | This item has changed. Select Refresh to see the latest version. | - | - | - | changed |

## 附件和导入结果（Attachments and import results）

| 简体中文 | English | Windows | Android | Apple | Web |
| --- | --- | --- | --- | --- | --- |
| 附件 | Attachment | Attachment | attachment_default | - | - |
| {0}：{1} | {0} — {1} | AttachmentFailure | - | - | - |
| 附件已保存 | Attachment saved | AttachmentSaved | attachment_saved | - | - |
| 下载并保存 | Download and save | DownloadAndSave | file_download | - | - |
| 另存为 | Save as | SaveAs | file_save_as | - | - |
| 本机附件缺失或损坏，请恢复原件后重试。 | The local attachment is missing or damaged. Restore the original file and try again. | LocalAttachmentUnavailable | local_attachment_unavailable | - | - |
| 无法读取文件 | Could not read the file. | - | could_not_read_the_file | - | - |
| 无法保存文件 | Could not save the file. | - | could_not_save_the_file | - | - |
| 选择要从 Microsoft To Do 导入的列表。 | Choose which Microsoft To Do lists to import. | - | microsoft_access_detail | Choose which Microsoft To Do lists to import. | - |
| 共享 | Shared | - | microsoft_shared | Shared | - |
| {0}（共享） | {0} (shared) | GraphShared | - | - | - |
| 重新选择列表或附件 | Change lists or attachments | - | microsoft_change_lists | Change List Selection | - |
| 正在导入 Dayplify… | Importing to Dayplify… | - | microsoft_importing | Importing… | - |
| 已存在的项目不会被覆盖。 | Existing items won’t be overwritten. | - | keep_existing_items | - | - |
| \n\n已存在的项目不会被覆盖。 | \n\nExisting items won’t be overwritten. | KeepExisting | - | - | - |
| 选择 Graph JSON 文件，预览后再导入。已存在的项目不会被覆盖。 | Preview a Graph JSON file before importing. Existing items won’t be overwritten. | - | - | Choose a prepared Graph JSON file. Preview it before importing. Existing items keep your edits. | - |
| 源资料会随任务一起同步。请先更新同步服务和所有客户端，再导入。 | Source metadata will sync with your tasks. Update the server and all clients before importing. | UploadOnSync | imported_content_will_also_sync_to | Source metadata will sync with your tasks. Update the server and all clients before importing. | - |
| 附件 | Attachments | - | import_attachments | Attachments | admin.attachments |
| 已跳过的列表和任务 | Lists and tasks skipped | - | already_imported | Previously imported | - |
| 已跳过的列表和任务：{0} | Lists and tasks skipped: {0} | ImportSkipped | - | - | - |
| 补存源资料 | Source records added | - | import_backfilled | Source records added | - |
| 补存 {0} 条源资料 | Source records added: {0} | ImportBackfilled | source_records_saved | Source records added: %@ | - |
| 已导入 {0} 个列表和 {1} 个任务。 | Lists imported: {0}\nTasks imported: {1} | Imported | import_complete | Lists imported: %@\nTasks imported: %@ | - |
| 已导入 {0} 个列表、{1} 个任务和 {2} 份附件。 | Lists imported: {0}\nTasks imported: {1}\nAttachments imported: {2} | ImportedWithAttachments | - | - | - |

## 空间和同步状态（Workspaces and sync status）

| 简体中文 | English | Windows | Android | Apple | Web |
| --- | --- | --- | --- | --- | --- |
| 当前空间 | Current workspace | CurrentWorkspace | current_workspace | - | - |
| 切换空间 | Switch workspace | Workspace | switch_account | - | - |
| 空间已切换，请重试。 | The workspace changed. Try again. | - | account_changed | The workspace changed. Try again. | - |
| 无法打开账号，已切换到本机空间。{0} | Couldn’t open your account. Using the local workspace. {0} | AccountLoadError | account_load_error | Couldn’t open your account. Using the local workspace. %@ | - |
| 资料库不存在或账号不匹配，请检查本地文件或重新登录。 | This library is missing or belongs to another account. Check the local files or sign in again. | - | workspace_unavailable | This library is missing or belongs to another account. Check the local files or sign in again. | - |
| 等待同步 | Waiting to sync | AwaitingSync | awaiting_sync | Waiting to sync | - |
| {0} 项修改待同步 | {0} change to sync | PendingOne | plurals/sync_changes.one | - | - |
| {0} 项修改待同步 | {0} changes to sync | PendingOther | plurals/sync_changes.other | - | - |
| {0} 项修改待同步 | Pending changes: {0} | - | - | Pending changes: %@ | - |
| {0} 项修改待核对或补齐附件 | Awaiting verification or missing files: {0} | WaitingChanges | waiting_restore | Waiting for recovery: %@ | - |
| 尚待同步的修改中，有 {0} 项需核对或补齐附件。请重试同步。如果缺少附件，请让存有原件的设备联网同步。 | Changes awaiting verification or missing files: {0}. Try syncing again. If attachments are missing, sync from the devices with the original files. | WaitingDetails | - | - | - |
| 上次同步 {0} | Synced at {0} | SyncedAt | - | - | - |
| 暂时离线，稍后重试 | Offline, retrying soon | OfflineRetrying | - | - | - |
| 任务仅保存在本机 | Tasks stay on this PC | OnThisDeviceOnly | - | - | - |
| 登录或注册 | Sign in or register | SignInOrRegister | - | - | - |
| {0} 项任务仅保存在本机 | {0} task saved only on this device | - | plurals/local_task_count.one | - | - |
| {0} 项任务仅保存在本机 | {0} tasks saved only on this device | - | plurals/local_task_count.other | - | - |
| 无法连接本地核心 | Could not reach the local core. | CoreUnavailable | could_not_reach_the_local_core | - | - |
| 此设备已退出登录，但未能撤销服务器会话。 | Signed out on this device. Couldn’t revoke the server session. | - | sign_out_offline | Signed out on this device. The server session could not be revoked. | - |
| 本机已移除登录凭据，但未能在服务器上注销会话。 | The saved session was removed from this PC. Couldn’t revoke the session on the server. | RevokeFailed | - | - | - |
| 有 {0} 项修改待同步。退出后将移除本机登录凭据。文件和修改会保留，重新登录后可继续使用。 | Pending changes: {0}. Signing out removes the saved login from this PC. Local files and changes remain available when you sign back in. | SignOutHint | - | - | - |
| 在浏览器中用同步账号重新登录，即可查看登录记录、管理会话或修改密码。 | Sign in again with your sync account in a browser to review sign-ins, manage sessions or change your password. | SignInSecurityHint | sign_in_security_hint | Sign in again with your sync account in a browser to review sign-ins, manage sessions or change your password. | - |
| 无法打开账号安全页面，请检查服务器地址和默认浏览器。 | Could not open the security page. Check your server address and default browser. | SignInSecurityError | sign_in_security_error | Could not open the security page. Check your server address and default browser. | - |
| 用户名为 3 至 32 个英文字母、数字、点、下划线或连字符，不区分大小写。密码为 8 至 128 个字符。请确认服务器已开放注册。 | Use 3–32 letters (A–Z), digits, periods, underscores or hyphens. Usernames are case-insensitive. Passwords must have 8–128 characters. Registration must be enabled on the server. | - | - | Use 3–32 letters (A–Z), digits, periods, underscores or hyphens. Usernames are case-insensitive. Passwords must have 8–128 characters. | - |

## 网页登录和会话（Web sign-in and sessions）

| 简体中文 | English | Windows | Android | Apple | Web |
| --- | --- | --- | --- | --- | --- |
| 正在登录… | Signing in… | - | - | - | signingIn<br>account.loading |
| 请使用 HTTPS 或通过本机 localhost 访问后登录。 | Use HTTPS or open this page on localhost to sign in. | - | - | - | insecure<br>account.insecure |
| 请检查用户名和密码后重试。 | Check your username and password and try again. | - | - | - | denied<br>account.unauthorized |
| 本次登录已失效，请重新登录。 | Your session has ended. Please sign in again. | - | - | - | expired<br>account.expired |
| 请求过于频繁，请稍后再试。 | Too many requests. Please wait and try again. | - | - | - | busy<br>account.busy<br>admin.busy |
| 无法连接服务器，请检查网络后重试。 | Couldn’t connect to the server. Check your connection and try again. | - | could_not_connect_to_the_server | - | failed<br>account.failed |
| 无法登录，请稍后重试。 | Couldn’t sign in. Try again later. | - | - | - | signInError<br>account.signInError |
| 使用 Dayplify 同步账号登录，查看登录记录、管理会话和修改密码。30 分钟后或重新加载页面时需要重新登录。 | Use your Dayplify sync account to review sign-ins, manage sessions and change your password. This page signs you out after 30 minutes or when you reload it. | - | - | - | account.intro |
| 有效会话 | Active sessions | - | - | - | account.sessions<br>admin.sessions |
| 个人中心 | Account page | - | - | - | account.browser<br>admin.browser |
| 网页版任务 | Dayplify Web | - | - | - | account.webTasks<br>admin.webTasks |
| 已创建账号 | Account created | - | - | - | account.register<br>admin.createDone |
| 正在刷新… | Refreshing… | - | - | - | account.reading<br>admin.reading |
| 正在保存… | Saving… | - | - | - | account.saving<br>admin.saving |
| 到期时间 | Expires | - | - | - | account.expires<br>admin.expires |
| 本地时间 | Local time | - | - | - | account.timeZone<br>admin.time |
| 请输入 8 至 128 个字符。 | Use 8–128 characters. | - | - | - | account.rule<br>admin.passwordRule |
| 更改已保存，但刷新失败。请点击“刷新”查看最新内容。 | Changes saved, but the page couldn’t refresh. Select Refresh to see the latest data. | - | - | - | admin.savedError |
| 无法确认更改结果，请刷新概览后再试。 | Couldn’t verify the latest state. Refresh the overview before trying again. | - | - | - | admin.stale |
| 已保存，但未能重新读取任务。请点击“刷新”查看结果。 | Saved, but couldn't reload tasks. Select Refresh to see your changes. | - | - | - | savedError |

## 界面和版本信息（Interface and version details）

| 简体中文 | English | Windows | Android | Apple | Web |
| --- | --- | --- | --- | --- | --- |
| 版本 {0} | Version {0} | AppVersion | - | Version %@ | - |
| Android 预览版 | Android preview | - | android_preview | - | - |
| 确定 | OK | OK | ok | - | - |
| 好 | OK | - | - | OK | - |

## Windows 操作提示（Windows action hints）

| 简体中文 | English | Windows | Android | Apple | Web |
| --- | --- | --- | --- | --- | --- |
| {0}\n\n打开帐户详细信息和应用设置 | {0}\n\nOpens your account details and app settings | AccountTip | - | - | - |
| 搜索任务（Ctrl + F） | Search your tasks (Ctrl + F) | SearchTip | - | - | - |
| 新建列表（Ctrl + L）\n\n添加一个列表 | New list (Ctrl + L)\n\nAdd a list | NewListTip | - | - | - |
| {0}（进行交互来重命名）。 | {0} (interact to rename). | ListRenameTip | - | - | - |
| 列表选项 | List options | ListOptions | - | - | - |
| “更多”按钮 | More button | SearchMoreTip | - | - | - |
| 在“{0}”中添加任务 | Add a task in “{0}” | AddTaskToListTip | - | - | - |
| 点击以查看任务详细信息 | Tap to view the task’s details | OpenTaskTip | - | - | - |
| 完成任务\n\n在已完成和未完成任务间切换 | Complete task\n\nToggles the task between complete and incomplete | CompleteTaskTip | - | - | - |
| 添加到“我的一天”。 | Add to My Day. | AddSuggestionTip | - | - | - |
| 按重要性排序 | Sorted by importance | SortedByImportance | - | - | - |
| 按截止日期排列 | Sorted by due date | SortedByDueDate | - | - | - |
| 按字母顺序排列 | Sorted alphabetically | SortedAlphabetically | - | - | - |
| 展开 {0} 组任务（共 1 个） | Expand {0} set of 1 task | ExpandGroupOne | - | - | - |
| 展开 {0} 组任务（共 {1} 个） | Expand {0} set of {1} tasks | ExpandGroupOther | - | - | - |
| 折叠 {0} 组任务（共 1 个） | Collapse {0} set of 1 task | CollapseGroupOne | - | - | - |
| 折叠 {0} 组任务（共 {1} 个） | Collapse {0} set of {1} tasks | CollapseGroupOther | - | - | - |
| 关闭详细信息视图 | Dismiss detail view | HideDetails | - | - | - |
| 取消排序 | Remove sort | RemoveSort | - | - | - |
| 反转排序方向 | Reverse sort order | ReverseSortOrder | - | - | - |

## 共享核心提示（Shared diagnostics）

修改[共享核心提示](../crates/core/src/language.rs)时，请保留底层错误详情和核验导入时使用的原始警告。命令行的“登录记录与安全”和“{0} 的值无效。”由[服务端双语测试](../crates/server/tests/cli.rs)单独检查。

Keep the underlying error details and the warning keys used to verify imports when editing the shared messages below. Separate CLI tests cover “Sign-in history and security” and “Invalid value for {0}.”

| 简体中文 | English |
| --- | --- |
| 此项在编辑时已更新。请先复制要保留的修改，重新打开后再试。 | This item changed while you were editing. Copy any edits you want to keep, reopen the item and try again. |
| 本机附件缺失或损坏，请恢复原件后重试。 | The local attachment is missing or damaged. Restore the original file and try again. |
| 无法读取文件 | Could not read the file. |
| 无法保存文件 | Could not save the file. |
| 请输入有效的服务器地址。 | Enter a valid server address. |
| 无法连接服务器，请检查网络后重试。 | Couldn’t connect to the server. Check your connection and try again. |
| 无法读取服务器响应，请重试。 | Couldn’t read the server response. Try again. |
| 服务器未能完成请求，请稍后重试。 | The server couldn’t complete the request. Try again later. |
| 请求过于频繁，请稍后再试。 | Too many requests. Please wait and try again. |
| 本次登录已失效，请重新登录。 | Your session has ended. Please sign in again. |
