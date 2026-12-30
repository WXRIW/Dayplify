using System.Reflection;
using Dayplify.Graph;
using Microsoft.Identity.Client;

namespace Dayplify;

// Only the public application ID may be saved. MSAL's token cache belongs
// to this import and is never serialized into a Dayplify workspace.
internal static class MicrosoftTodo
{
    private static readonly string[] Scopes = ["https://graph.microsoft.com/Tasks.Read"];
    private static string SettingsPath => Path.Combine(App.DataRoot, "microsoft-todo-client-id.txt");

    internal static bool ValidId(string? value) =>
        Guid.TryParseExact(value?.Trim(), "D", out var id) && id != Guid.Empty;

    internal static string ConfiguredId()
    {
        string? environment = Environment.GetEnvironmentVariable("DAYPLIFY_MICROSOFT_CLIENT_ID");
        if (ValidId(environment)) return environment!.Trim();
        if (File.Exists(SettingsPath))
        {
            var saved = File.ReadAllText(SettingsPath).Trim();
            if (ValidId(saved)) return saved;
        }
        string? bundled = typeof(MicrosoftTodo).Assembly.GetCustomAttributes<AssemblyMetadataAttribute>()
            .FirstOrDefault(attr => attr.Key == "MicrosoftTodoClientId")?.Value;
        return ValidId(bundled) ? bundled!.Trim() : "";
    }

    internal static IPublicClientApplication CreateClient(string clientId) =>
        PublicClientApplicationBuilder.Create(clientId)
            .WithAuthority(AzureCloudInstance.AzurePublic, AadAuthorityAudience.AzureAdAndPersonalMicrosoftAccount)
            .WithRedirectUri("http://localhost")
            .Build();

    internal static async Task<(string Account, TodoGraph Graph, Func<CancellationToken, Task<TodoGraph>> AuthorizeAttachments)> SignInAsync(
        string clientId, HttpClient http, CancellationToken ct)
    {
        var client = CreateClient(clientId);
        var pages = MicrosoftCallback.Create(Ui.Language, Ui.Get);
        using var timeout = CancellationTokenSource.CreateLinkedTokenSource(ct);
        timeout.CancelAfter(TimeSpan.FromMinutes(5));
        var token = await client.AcquireTokenInteractive(Scopes)
            .WithUseEmbeddedWebView(false)
            .WithSystemWebViewOptions(new SystemWebViewOptions
            {
                HtmlMessageSuccess = pages.Success,
                HtmlMessageError = pages.ErrorFormat
            })
            .WithPrompt(Prompt.SelectAccount)
            .ExecuteAsync(timeout.Token);
        ct.ThrowIfCancellationRequested();
        if (clientId != ConfiguredId())
            File.WriteAllText(SettingsPath, clientId);
        var account = token.Account;
        async Task<string> GetToken(bool forceRefresh, CancellationToken cancel)
        {
            if (forceRefresh || token.ExpiresOn <= DateTimeOffset.UtcNow.AddMinutes(3))
                token = await client.AcquireTokenSilent(Scopes, account).WithForceRefresh(true)
                    .ExecuteAsync(cancel).ConfigureAwait(false);
            return token.AccessToken;
        }
        // Never request additional access on sign-in or during normal retries.
        // The optional action in the review uses a separate Graph reader so
        // only the missing attachment GETs use this token.
        async Task<TodoGraph> AuthorizeAttachments(CancellationToken cancel)
        {
            string[] scopes = ["https://graph.microsoft.com/Tasks.ReadWrite"];
            AuthenticationResult access;
            try
            {
                access = await client.AcquireTokenSilent(scopes, account).ExecuteAsync(cancel);
            }
            catch (MsalUiRequiredException)
            {
                access = await client.AcquireTokenInteractive(scopes)
                    .WithAccount(account)
                    .WithUseEmbeddedWebView(false)
                    .WithSystemWebViewOptions(new SystemWebViewOptions
                    {
                        HtmlMessageSuccess = pages.Success,
                        HtmlMessageError = pages.ErrorFormat
                    })
                    .WithPrompt(Prompt.Consent)
                    .ExecuteAsync(cancel);
            }
            if (string.IsNullOrEmpty(account.HomeAccountId?.Identifier) ||
                account.HomeAccountId.Identifier != access.Account?.HomeAccountId?.Identifier ||
                access.TenantId != token.TenantId)
                throw new TodoGraphException("GraphAccountChanged");
            return new TodoGraph(http, _ => Task.FromResult(access.AccessToken));
        }
        return (account.Username, new TodoGraph(http, cancel => GetToken(false, cancel), cancel => GetToken(true, cancel)),
            AuthorizeAttachments);
    }
}
