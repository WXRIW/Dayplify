# 报告安全问题

[Read in English](#reporting-a-security-issue)

如发现可能导致他人越权访问或修改任务、附件、账号、备份的问题，或在源码、发布包中发现疑似泄露的凭据，请私下联系维护者。

在仓库的 **Security** 页面查找 **Report a vulnerability**。如果没有这个入口，在公开渠道只询问私下联系方式，等取得联系后再发送细节。请避免在公开 Issue、拉取请求或评论里贴出复现方法。

私下报告时，请写清楚受影响的版本、操作系统、部署方式和可能造成的影响。用虚构数据说明重现问题的最少步骤。发现疑似凭据时，只需给出文件路径和字段名。请勿发送真实密码、令牌、数据库、附件、导出文件或备份。

如果你在自己的账号里看到了陌生登录，可以先到[个人中心](server.md#登录记录与安全)撤销对应会话或更改密码。其他使用问题见[文档目录](README.md)。

## Reporting a security issue

Contact the maintainers privately if you find a way to access or change another person’s account, tasks, attachments or backups. Use the same channel if you suspect that a repository file or release contains credentials.

Look for **Report a vulnerability** on the repository’s **Security** page. If that option is unavailable, ask publicly for a private contact method and wait for a reply before sending details. Keep reproduction steps out of public issues, pull requests and comments.

In your private report, describe the affected versions, operating system, deployment and potential impact. Give the shortest reproduction you can using synthetic data. For exposed credentials, identify the file and field without copying the value. Leave out real passwords, tokens, databases, attachments, exports and backups.

If you noticed an unfamiliar sign-in on your own account, use the [account page](server.en.md#sign-in-history-and-security) to revoke the session or change your password. For other questions, see the [documentation](README.md).
