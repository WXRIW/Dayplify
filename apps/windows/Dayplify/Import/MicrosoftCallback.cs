using System.Net;
using System.Security.Cryptography;
using System.Text;

namespace Dayplify;

// MSAL serves a single response on a short-lived loopback port. Keep the artwork,
// favicon, styles and close action in that response, with no subsequent requests.
internal static class MicrosoftCallback
{
    private static string ReadAsset(string name)
    {
        using var stream = typeof(MicrosoftCallback).Assembly.GetManifestResourceStream("Dayplify." + name)
            ?? throw new InvalidOperationException("Missing Dayplify resource: " + name);
        using var reader = new StreamReader(stream, Encoding.UTF8);
        return reader.ReadToEnd();
    }

    internal static (string Success, string ErrorFormat) Create(string language, Func<string, string> text)
    {
        var logo = Convert.ToBase64String(Encoding.UTF8.GetBytes(ReadAsset("Mark.svg")));
        string Label(string key) => WebUtility.HtmlEncode(text(key));
        var page = ReadAsset("MicrosoftCallback.html")
            .Replace("@language@", WebUtility.HtmlEncode(language))
            .Replace("@nonce@", Convert.ToBase64String(RandomNumberGenerator.GetBytes(16)))
            .Replace("@logo@", "data:image/svg+xml;base64," + logo)
            .Replace("@close@", Label("GraphWebClose"))
            .Replace("@shortcut@", Label("GraphWebShortcut"));

        string Render(string state, string title, string detail) => page
            .Replace("@state@", state)
            .Replace("@title@", Label(title))
            .Replace("@detail@", Label(detail));

        var success = Render("success", "GraphWebSuccess", "GraphWebContinue");
        var error = Render("incomplete", "GraphWebIncomplete", "GraphWebRetry");
        // MSAL runs string.Format only on the error message. Keep all braces
        // literal and never include provider messages or account information.
        return (success, error.Replace("{", "{{").Replace("}", "}}"));
    }
}
