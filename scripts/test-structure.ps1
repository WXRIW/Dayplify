# Run from a Git checkout with PowerShell 7. No platform SDKs are required.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$files = @(git -C $root -c core.quotepath=false ls-files --cached --others --exclude-standard)
if ($LASTEXITCODE -ne 0) { throw 'Cannot list repository files.' }

# SQLite is only part of a workspace. Check attachment paths and the file
# names used by the deployment guide and the native export dialogs as well.
$privatePaths = @(
    '.env', '.env.local', 'team-a.env', 'admin-token', 'admin-token.txt', 'metrics-token',
    'server/accounts.db-wal', 'server/users/example/files/blob', 'Offline/files/blob',
    'Profiles/example/files/blob', 'backup-001/manifest.json', 'backup-001.tar.gz',
    'Microsoft To Do 2026.json', 'Microsoft-To-Do.json', 'apps/android/keystore.properties',
    'microsoft-todo-client-id.txt', 'AuthKey_example.p8', 'Dayplify.apk', 'Dayplify.msix',
    'team.env.local', 'active-workspace', 'Profiles/example/colors.json', 'Offline/colors.json',
    'snapshots/Backup-001/manifest.json', 'Backup-001.zip', 'Dayplify-win-arm64.zip',
    'dayplify-server-linux-arm64.tar.gz', 'apps/apple/Test.xcresult/Info.plist',
    'apps/apple/Dayplify.xcodeproj/project.xcworkspace/contents.xcworkspacedata'
)
$ignored = @(git -C $root check-ignore --no-index -- @privatePaths)
if ($LASTEXITCODE -gt 1) { throw 'Cannot check Git ignore rules.' }
foreach ($path in $privatePaths) {
    if ($path -cnotin $ignored) { throw "Private path is not ignored: $path" }
}
$tracked = @(git -C $root ls-files --cached --ignored --exclude-per-directory=.gitignore)
if ($LASTEXITCODE -ne 0) { throw 'Cannot check tracked files.' }
if ($tracked) { throw "Tracked files match repository ignore rules: $($tracked -join ', ')" }
Write-Output 'PASS private data and build output exclusions'

# Check exact spelling on Windows too. A local build output must not satisfy
# a source link that would break on a clean checkout.
$paths = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
foreach ($file in $files) {
    if (!(Test-Path -LiteralPath (Join-Path $root $file))) { continue }
    $path = $file
    while ($paths.Add($path) -and $path.Contains('/')) {
        $path = $path.Substring(0, $path.LastIndexOf('/'))
    }
}

function Resolve-DayplifySource([string]$owner, [string]$link) {
    $base = Split-Path -Parent (Join-Path $root $owner)
    $full = [IO.Path]::GetFullPath($link.Replace('\', '/'), $base)
    $relative = [IO.Path]::GetRelativePath($root, $full).Replace('\', '/')
    if ($relative -ne '.' -and !$paths.Contains($relative)) {
        throw "Missing, ignored or mis-cased path in $owner -> $link"
    }
    return $relative
}

# Index GitHub-style ATX headings before checking links to other pages.
$headings = @{}
$links = @{}
foreach ($file in $paths -clike '*.md') {
    $ids = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    $headings[$file] = $ids
    $fence = $null
    $links[$file] = foreach ($line in Get-Content -LiteralPath (Join-Path $root $file) -Encoding UTF8) {
        if ($fence) {
            if ($line -match $fence) { $fence = $null }
            continue
        }
        if ($line -match '^ {0,3}(`{3,}|~{3,})') {
            # The closing fence uses the same character at least as many times.
            $fence = '^ {0,3}' + $Matches[1] + $Matches[1][0] + '*\s*$'
            continue
        }
        if ($line -match '^ {0,3}#{1,6}\s+(.+)$') {
            $title = $Matches[1].Trim() -replace '\s+#+$', '' -replace '\[([^\]]+)\]\([^)]+\)', '$1'
            $slug = ($title.ToLowerInvariant() -replace '[^\w -]', '').Replace(' ', '-')
            $id = $slug
            $suffix = 1
            while (!$ids.Add($id)) { $id = "$slug-$suffix"; $suffix++ }
        }
        foreach ($match in [regex]::Matches($line, '\]\(([^)]+)\)')) { $match.Groups[1].Value }
        foreach ($match in [regex]::Matches($line, '<(?:img|a)\b[^>]*?\s(?:src|href)="([^"]+)"')) { $match.Groups[1].Value }
    }
}
foreach ($file in $links.Keys) {
    foreach ($link in $links[$file]) {
        if ($link -match '^(?:[a-z][\w+.-]*:|//)') { continue }
        $path, $fragment = $link -split '#', 2
        $target = if ($path) { Resolve-DayplifySource $file ([Uri]::UnescapeDataString($path)) } else { $file }
        if ($fragment -and $headings.ContainsKey($target) -and !$headings[$target].Contains([Uri]::UnescapeDataString($fragment))) {
            throw "Missing Markdown heading in $file -> $link"
        }
    }
}
Write-Output 'PASS local documentation links and heading anchors'

$solution = 'apps/windows/Dayplify.sln'
$source = Get-Content -LiteralPath (Join-Path $root $solution) -Raw -Encoding UTF8
$projects = foreach ($match in [regex]::Matches($source, '"([^"]+\.csproj)"')) {
    $project = Resolve-DayplifySource $solution $match.Groups[1].Value
    $xml = [xml](Get-Content -LiteralPath (Join-Path $root $project) -Raw -Encoding UTF8)
    foreach ($reference in $xml.SelectNodes('//ProjectReference')) {
        [void](Resolve-DayplifySource $project $reference.Include)
    }
    $project
}
if (!$projects -or (Compare-Object @($paths -clike 'apps/windows/*.csproj') @($projects) -CaseSensitive)) {
    throw "The Windows projects and $solution differ."
}
Write-Output 'PASS Windows solution and project references'

foreach ($file in $paths -clike 'apps/android/app/src/*/java/*.kt') {
    $expected = ($file -split '/java/', 2)[1] -replace '/[^/]+$', '' -replace '/', '.'
    $package = Select-String -LiteralPath (Join-Path $root $file) -Pattern '^package\s+([\w.]+)' -Encoding UTF8
    if (!$package -or $package.Matches[0].Groups[1].Value -cne $expected) {
        throw "Kotlin package does not match $file"
    }
}
Write-Output 'PASS Android package paths'

foreach ($file in $paths -clike 'crates/server/web/*index.html') {
    $html = Get-Content -LiteralPath (Join-Path $root $file) -Raw -Encoding UTF8
    $ids = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($id in [regex]::Matches($html, '\sid="([^"]+)"')) {
        if (!$ids.Add($id.Groups[1].Value)) { throw "Duplicate $($id.Value) in $file" }
    }
    foreach ($asset in [regex]::Matches($html, '(?:src|href)="([^"]+\.(?:js|css))"')) {
        $path = Resolve-DayplifySource $file $asset.Groups[1].Value
        if (!$path.EndsWith('.js')) { continue }
        $source = Get-Content -LiteralPath (Join-Path $root $path) -Raw -Encoding UTF8
        # Dynamic IDs (such as list groups) are created at runtime.
        foreach ($ref in [regex]::Matches($source, '(?:byId|\$)\("([^"]+)"\)')) {
            if (!$ids.Contains($ref.Groups[1].Value)) { throw "$path references missing $($ref.Value) in $file" }
        }
    }
    Write-Output "PASS $file assets and element IDs"
}

$mark = Get-FileHash -LiteralPath (Join-Path $root 'assets/branding/Mark.svg')
foreach ($platform in 'iOS', 'macOS') {
    $icon = "apps/apple/Icons/$platform.xcassets/DayplifyMark.imageset/Mark.svg"
    if ((Get-FileHash -LiteralPath (Join-Path $root $icon)).Hash -ne $mark.Hash) {
        throw "Refresh $icon with apps/apple/make-icons.swift"
    }
}
Write-Output 'PASS Apple asset catalogs match the shared mark'
& "$PSScriptRoot/test-localization.ps1"
