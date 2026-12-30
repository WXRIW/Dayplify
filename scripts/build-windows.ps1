# Run in PowerShell with the matching Windows Rust MSVC toolchain installed.
[CmdletBinding()]
param([switch]$Offline, [switch]$Test, [switch]$Zip, [guid]$MicrosoftTodoClientId)

$ErrorActionPreference = 'Stop'
$root = (Get-Item -LiteralPath "$PSScriptRoot\..").FullName
$originalPath = $env:PATH
Push-Location -LiteralPath $root
try {
    # A terminal opened before rustup was installed can have a stale PATH.
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
    $cargoBin = Join-Path $cargoHome 'bin'
    if (Test-Path -LiteralPath (Join-Path $cargoBin 'cargo.exe')) {
        $env:PATH = "$cargoBin;$originalPath"
    }
    $toolchain = (rustc -vV | Select-String -Pattern '^host: (.+)$').Matches[0].Groups[1].Value
    $platform = switch ($toolchain) {
        'aarch64-pc-windows-msvc' { 'ARM64' }
        'x86_64-pc-windows-msvc'  { 'x64' }
        default { throw "Unsupported Windows toolchain: $toolchain" }
    }
    $package = Join-Path $root "artifacts\Dayplify-win-$($platform.ToLowerInvariant())"
    if ($Zip) {
        # Always package a new directory, so obsolete files or local data
        # from a previous build can never be included in the archive.
        $release = Join-Path $root "artifacts\release-$(Get-Date -Format 'yyyyMMdd-HHmmss')"
        $package = Join-Path $release "Dayplify-win-$($platform.ToLowerInvariant())"
        if (Test-Path -LiteralPath $release) { throw 'Release directory already exists' }
    }
    $solution = 'apps/windows/Dayplify.sln'
    $project = 'apps/windows/Dayplify/Dayplify.csproj'
    $cargoArgs = @('--workspace', '--locked', '--target-dir', 'target')
    if ($Offline) { $cargoArgs += '--offline' }
    if (!$Offline) {
        dotnet restore $solution "-p:Platform=$platform" -p:Configuration=Release
        if ($LASTEXITCODE -ne 0) { throw 'NuGet restore failed' }
    }
    if ($Test) {
        & "$PSScriptRoot\test-localization.ps1"
        dotnet run --project apps/windows/Dayplify.Graph.Tests --no-restore -c Release
        if ($LASTEXITCODE -ne 0) { throw 'Microsoft To Do tests failed' }
        cargo fmt --all -- --check
        if ($LASTEXITCODE -ne 0) { throw 'Formatting check failed' }
        cargo clippy --all-targets @cargoArgs -- -D warnings
        if ($LASTEXITCODE -ne 0) { throw 'Clippy failed' }
        cargo test @cargoArgs
        if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed' }
    }
    cargo build @cargoArgs --release
    if ($LASTEXITCODE -ne 0) { throw 'Rust build failed' }
    $publishOptions = @("-p:RustRoot=$root\target\release")
    if ($MicrosoftTodoClientId -and $MicrosoftTodoClientId -ne [guid]::Empty) {
        $publishOptions += "-p:MicrosoftTodoClientId=$MicrosoftTodoClientId"
    }
    dotnet publish $project --no-restore -c Release "-p:Platform=$platform" @publishOptions -o $package --nologo -v:minimal
    if ($LASTEXITCODE -ne 0) { throw 'WinUI publish failed' }
    Copy-Item -LiteralPath 'target\release\dayplify-server.exe' -Destination $package
    # Reuse the app icon without shipping the Xcode asset catalog.
    $readmeIcon = 'apps/apple/Icons/macOS.xcassets/AppIcon.appiconset/Icon-128@2x.png'
    Copy-Item -LiteralPath $readmeIcon -Destination (Join-Path $package 'Assets\Dayplify.png')
    foreach ($guide in 'README.md', 'README.en.md') {
        $text = Get-Content -LiteralPath $guide -Raw -Encoding UTF8
        $text = $text.Replace($readmeIcon, 'Assets/Dayplify.png')
        $text = $text -replace '(?s)<!-- source-only -->.*?<!-- /source-only -->\r?\n\r?\n', ''
        Set-Content -LiteralPath (Join-Path $package $guide) -Value $text -Encoding UTF8 -NoNewline
    }
    foreach ($file in @(
        'samples\graph-todo.json', 'samples\graph-todo.en.json',
        'docs\guide.md', 'docs\guide.en.md',
        'docs\graph-import.md', 'docs\graph-import.en.md',
        'docs\server.md', 'docs\server.en.md',
        'docs\images\windows.png', 'docs\images\macos.png', 'docs\images\android.png',
        'docs\images\ios.png', 'docs\images\ipados.png',
        'docs\images\server-web.png', 'docs\images\server-web.en.png',
        'docs\images\server-admin.png', 'docs\images\server-admin.en.png',
        'docs\images\server-personal.png', 'docs\images\server-personal.en.png',
        'docs\images\server-account.png', 'docs\images\server-account.en.png'
    )) {
        $folder = Join-Path $package (Split-Path -Parent $file)
        [void][IO.Directory]::CreateDirectory($folder)
        Copy-Item -LiteralPath $file -Destination $folder
    }
    foreach ($file in @('LICENSE','App.xbf','MainWindow.xbf','SettingsPage.xbf','LoginDialog.xbf','WorkspaceDialog.xbf','zh-CN\Dayplify.resources.dll','Dayplify.pri','Dayplify.exe','Dayplify.Graph.dll','CommunityToolkit.WinUI.Controls.SettingsControls.dll','Microsoft.Identity.Client.dll','dayplify_core.dll','Assets\Mark.svg','Assets\Dayplify.ico')) {
        if (!(Test-Path -LiteralPath (Join-Path $package $file) -PathType Leaf)) { throw "Package missing $file" }
    }
    if ((Get-FileHash -LiteralPath (Join-Path $package 'dayplify_core.dll')).Hash -ne (Get-FileHash -LiteralPath 'target\release\dayplify_core.dll').Hash) {
        throw 'Native library mismatch'
    }
    if ($Zip) {
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::CreateFromDirectory($package, "$package.zip")
        Get-FileHash -LiteralPath "$package.zip" | Format-List -Property Path,Hash
    }
    Write-Output "Package: $package"
} finally {
    $env:PATH = $originalPath
    Pop-Location
}
