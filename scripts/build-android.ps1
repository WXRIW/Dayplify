# Build the same Rust core and JSON interface as the desktop client.
[CmdletBinding()]
param(
    [string]$Sdk = $env:ANDROID_HOME,
    [string]$Ndk = $env:ANDROID_NDK_HOME,
    [string]$Gradle,
    [switch]$Offline,
    [switch]$NativeOnly,
    [switch]$Universal,
    [switch]$Test,
    [switch]$DeviceTests,
    [switch]$Isolated,
    [string]$Device
)

$ErrorActionPreference = 'Stop'
$root = (Get-Item -LiteralPath "$PSScriptRoot\..").FullName
if (!$Sdk) {
    $Sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk'
    if (!(Test-Path -LiteralPath "$Sdk\platforms\android-37.1\android.jar")) {
        $Sdk = 'C:\Program Files (x86)\Android\android-sdk'
    }
}
if (!$Ndk) {
    $Ndk = Join-Path $Sdk 'ndk\28.2.13676358'
    if (!(Test-Path $Ndk)) { $Ndk = Join-Path $env:LOCALAPPDATA 'Dayplify\AndroidTools\android-ndk-r28c' }
}
$llvm = Join-Path $Ndk 'toolchains\llvm\prebuilt\windows-x86_64\bin'
$clang = Join-Path $llvm 'clang.exe'
if (!(Test-Path $clang)) { throw 'Set ANDROID_NDK_HOME to an extracted NDK r28c.' }
$app = Join-Path $root 'apps\android'
$include = Join-Path $root 'crates\core\include'
$jni = Join-Path $app 'app\build\generated\jniLibs'
$targets = [ordered]@{ 'arm64-v8a' = 'aarch64-linux-android' }
if ($Universal) { $targets['x86_64'] = 'x86_64-linux-android' }
$nativeEnv = @{}
foreach ($target in $targets.Values) {
    $ccTarget = $target.Replace('-', '_')
    $cargoTarget = $ccTarget.ToUpperInvariant()
    $nativeEnv["CC_$ccTarget"] = $clang
    $nativeEnv["AR_$ccTarget"] = Join-Path $llvm 'llvm-ar.exe'
    $nativeEnv["CARGO_TARGET_${cargoTarget}_LINKER"] = $clang
    $nativeEnv["CARGO_TARGET_${cargoTarget}_RUSTFLAGS"] = "-C link-arg=--target=${target}26 -C link-arg=-Wl,-z,max-page-size=16384 -C strip=symbols"
}
$names = @('ANDROID_HOME', 'JAVA_HOME', 'PATH', 'GRADLE_OPTS') + @($nativeEnv.Keys)
$previous = @{}
foreach ($name in $names) { $previous[$name] = [Environment]::GetEnvironmentVariable($name) }
Push-Location -LiteralPath $root
try {
    $env:ANDROID_HOME = $Sdk
    $env:Path = "$HOME\.cargo\bin;$llvm;$env:Path"
    foreach ($name in $nativeEnv.Keys) { [Environment]::SetEnvironmentVariable($name, $nativeEnv[$name]) }
    foreach ($abi in $targets.Keys) {
        $target = $targets[$abi]
        $out = Join-Path $jni $abi
        $cargoArgs = @('build', '-p', 'dayplify-core', '--target', $target, '--release', '--locked', '--target-dir', 'target')
        if ($Offline) { $cargoArgs += '--offline' }
        cargo @cargoArgs
        if ($LASTEXITCODE) { throw "Rust cross-compile failed for $target" }
        [void][IO.Directory]::CreateDirectory($out)
        Copy-Item -LiteralPath "target\$target\release\libdayplify_core.so" -Destination $out
        & $clang "--target=${target}26" -O2 -shared -fPIC -Wall -Werror '-Wl,-z,defs' '-Wl,-z,max-page-size=16384' '-Wl,-soname,libdayplify_jni.so' -s "-I$include" "$app\app\src\main\cpp\dayplify.c" "-L$out" -ldayplify_core -o "$out\libdayplify_jni.so"
        if ($LASTEXITCODE) { throw "JNI build failed for $abi" }
    }
    if ($NativeOnly) { return }

    Set-Location -LiteralPath $app
    # Honor the wrapper's JAVA_HOME / PATH lookup before trying Visual Studio's JDK.
    if (!$env:JAVA_HOME -and !(Get-Command java.exe -CommandType Application -ErrorAction SilentlyContinue)) {
        $jdk = Get-ChildItem "$env:ProgramFiles\Android\openjdk\jdk-21*\bin\java.exe" -File -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if ($jdk) { $env:JAVA_HOME = $jdk.Directory.Parent.FullName }
    }
    if ($env:JAVA_HOME) { $env:Path = "$env:JAVA_HOME\bin;$env:Path" }
    if (!$Gradle) { $Gradle = Join-Path $app 'gradlew.bat' }
    if ($env:HTTPS_PROXY -and !$env:GRADLE_OPTS) {
        $proxy = [uri]$env:HTTPS_PROXY
        $env:GRADLE_OPTS = "-Dhttps.proxyHost=$($proxy.Host) -Dhttps.proxyPort=$($proxy.Port)"
    }
    $variant = if ($Isolated) { 'Qa' } else { 'Debug' }
    $build = $variant.ToLowerInvariant()
    $tasks = @(":app:assemble$variant", '--console=plain', '-PdayplifyNativeBuilt=true')
    $tasks += "-PdayplifyUniversal=$($Universal.IsPresent.ToString().ToLowerInvariant())"
    if ($Isolated) { $tasks += '-PdayplifyIsolated=true' }
    if ($Test) { $tasks += @(":app:test${variant}UnitTest", ":app:lint$variant") }
    if ($DeviceTests) { $tasks += ":app:assemble${variant}AndroidTest" }
    if ($Offline) { $tasks += '--offline' }
    & $Gradle @tasks
    if ($LASTEXITCODE) { throw 'Gradle build failed' }
    $suffix = if ($Isolated) { '-qa' } else { '' }
    $arch = if ($Universal) { 'universal' } else { 'arm64' }
    $dest = Join-Path $root "artifacts\Dayplify-android-$arch$suffix.apk"
    $apk = Join-Path $app "app\build\outputs\apk\$build\app-$build.apk"
    # A dependency may ship extra ABIs without our core or JNI library.
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($apk)
    try {
        if (!$archive.GetEntry('assets/LICENSE')) { throw 'APK missing assets/LICENSE' }
        foreach ($entry in $archive.Entries) {
            if ($entry.FullName -cmatch '^lib/([^/]+)/.+\.so$' -and !$targets.Contains($Matches[1])) {
                throw "Unexpected ABI in APK: $($Matches[1])"
            }
        }
        foreach ($abi in $targets.Keys) {
            foreach ($library in 'libdayplify_core.so', 'libdayplify_jni.so') {
                $entry = $archive.GetEntry("lib/$abi/$library")
                if (!$entry -or !$entry.Length) { throw "APK missing $abi/$library" }
            }
        }
    } finally { $archive.Dispose() }
    [void][IO.Directory]::CreateDirectory((Split-Path -Parent $dest))
    Copy-Item -LiteralPath $apk -Destination $dest
    Get-FileHash -LiteralPath $dest
    if ($Device) {
        $adb = Join-Path $Sdk 'platform-tools\adb.exe'
        & $adb -s $Device install -r $dest
        if ($LASTEXITCODE) { throw 'ADB install failed' }
        $pkg = if ($Isolated) { 'com.wxriw.dayplify.qa' } else { 'com.wxriw.dayplify' }
        & $adb -s $Device shell am start -W -n "$pkg/com.wxriw.dayplify.MainActivity"
        if ($LASTEXITCODE) { throw 'ADB launch failed' }
    }
} finally {
    Pop-Location
    foreach ($name in $names) { Set-Item -LiteralPath "Env:$name" -Value $previous[$name] }
}
