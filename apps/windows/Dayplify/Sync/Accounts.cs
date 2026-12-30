using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Dayplify;

// Passwords are sent only to the Rust authentication request. Both the saved
// sessions and the active selection are protected for this Windows user.
internal sealed class Accounts(string root)
{
    internal sealed record Saved(string? ActiveProfile, Core.Login[] Logins)
    {
        [System.Text.Json.Serialization.JsonIgnore]
        public Core.Login? Active => Logins.FirstOrDefault(item => item.Profile == ActiveProfile);
    }

    private string PathToFile => Path.Combine(root, "accounts.bin");
    private string Profiles => Path.Combine(root, "Profiles");

    public Core Open(Core.Login? login)
    {
        if (login == null) return new Core(Path.Combine(root, "Offline"), "Offline");
        if (login.Profile.Length != 64 || !login.Profile.All(char.IsAsciiHexDigitLower))
            throw new InvalidDataException(Ui.Get("InvalidProfile"));
        return new Core(Path.Combine(Profiles, login.Profile), login.Profile);
    }

    public async Task<(Core Workspace, JsonNode Snapshot)> LoadWorkspace(Core.Login? login)
    {
        var workspace = Open(login);
        // The snapshot request would otherwise create an unbound database
        // if the saved profile was moved or removed.
        if (login != null && !File.Exists(Path.Combine(workspace.Root, "dayplify.db")))
            throw new InvalidDataException(Ui.Get("InvalidProfile"));
        var snapshot = await workspace.Run(new { op = "snapshot" });
        if (snapshot["server"]?.GetValue<string>() != login?.Url)
            throw new InvalidDataException(Ui.Get("InvalidProfile"));
        // Check the core's account binding as well as the server. Two
        // different profiles can point to the same server.
        if (login != null)
        {
            var instance = snapshot["instance"]?.GetValue<string>();
            if (instance == null || Convert.ToHexStringLower(SHA256.HashData(
                Encoding.UTF8.GetBytes($"{login.Url}\n{instance}"))) != login.Profile)
                throw new InvalidDataException(Ui.Get("InvalidProfile"));
        }
        return (workspace, snapshot);
    }

    public async Task<Core.Login> Authenticate(bool register, string url, string username, string password)
    {
        var result = await new Core(Profiles).Run(new
        {
            op = register ? "register" : "login", url, username, password
        });
        return new Core.Login(result["username"]!.GetValue<string>(), result["url"]!.GetValue<string>(),
            result["profile"]!.GetValue<string>(), result["token"]!.GetValue<string>());
    }

    public Saved Load()
    {
        if (!File.Exists(PathToFile)) return new Saved(null, []);
        // Another app instance can atomically replace the file while we
        // decrypt the version we opened. Never block its rename.
        using var stream = File.Open(PathToFile, FileMode.Open, FileAccess.Read, FileShare.Read | FileShare.Delete);
        var encrypted = new byte[checked((int)stream.Length)];
        stream.ReadExactly(encrypted);
        var bytes = ProtectedData.Unprotect(encrypted, null, DataProtectionScope.CurrentUser);
        try
        {
            return JsonSerializer.Deserialize<Saved>(bytes) ?? throw new InvalidDataException(Ui.Get("InvalidProfile"));
        }
        finally { CryptographicOperations.ZeroMemory(bytes); }
    }

    // Serialize updates across app instances. Selecting a saved account cannot
    // restore a session that another window has already signed out of.
    public Core.Login? Select(Core.Login? next, bool authenticated = false, Core.Login? forget = null)
    {
        Directory.CreateDirectory(root);
        using var guard = File.Open(PathToFile + ".lock", FileMode.OpenOrCreate, FileAccess.Write, FileShare.None);
        var saved = Load().Logins.ToList();
        if (forget != null) saved.Remove(forget);
        Core.Login? replaced = null;
        if (next != null)
        {
            if (!authenticated && !saved.Contains(next))
                throw new InvalidDataException(Ui.Get("InvalidProfile"));
            // Another instance may have signed in while the dialog was open.
            // Revoke the session we actually replace, only after committing.
            if (authenticated)
                replaced = saved.FirstOrDefault(item => item.Profile == next.Profile && item != next);
            saved.RemoveAll(item => item.Profile == next.Profile);
            saved.Insert(0, next);
        }
        var bytes = JsonSerializer.SerializeToUtf8Bytes(new Saved(next?.Profile, saved.ToArray()));
        try
        {
            File.WriteAllBytes(PathToFile + ".tmp", ProtectedData.Protect(bytes, null, DataProtectionScope.CurrentUser));
            File.Move(PathToFile + ".tmp", PathToFile, true);
        }
        finally { CryptographicOperations.ZeroMemory(bytes); }
        return replaced;
    }
}
