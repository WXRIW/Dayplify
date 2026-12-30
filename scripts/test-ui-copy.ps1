# Check literals too. Many captions are assembled in code, outside the catalogs.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$files = @(git -C $root -c core.quotepath=false ls-files --cached --others --exclude-standard -- apps crates '*.md')
if ($LASTEXITCODE -ne 0 -or !$files) { throw 'Cannot list UI sources.' }

# U+00B7, U+2219 and U+30FB, including HTML/XML entities, language escapes and CSS escapes.
$dot = [regex]'(?ix)
    [·∙・] | & (?: middot | centerdot | \#0*(?:183|8729|12539) | \#x0*(?:b7|2219|30fb) ) ;
    | \\ (?: u (?: (?:0000)?(?:00b7|2219|30fb) | \{0*(?:b7|2219|30fb)\} )
             | x (?:0{0,2}b7|2219|30fb) | (?:0{0,4}b7|0{0,2}(?:2219|30fb)) (?![0-9a-f]) )'

# Check Chinese copy in source, not the names and notes supplied by users.
# Include encoded corner quotes. Leave Markdown links and file extensions intact.
$punctuation = [regex]'(?ix)
    [\u300c-\u300f\ufe41-\ufe44\uff62\uff63]
    | &\# (?: x0*(?:300[c-f]|fe4[1-4]|ff6[23]) | 0*(?:1230[0-3]|650(?:89|9[0-2])|6537[89]) ) ;
    | \\ (?: [ux](?:0000)?(?:300[c-f]|fe4[1-4]|ff6[23]) | u\{0*(?:300[c-f]|fe4[1-4]|ff6[23])\} )
    | [\u3400-\u9fff] (?: [,;:!?] | [ \t]*\( )
    | [\u3400-\u9fff]{2} \.(?![a-z0-9])
    | (?<!\]) \( [\u3400-\u9fff]
    | [0-9]–[0-9]+ [ \t]* [\u3400-\u9fff]'

# Allow only the specific metadata or title expression, never an entire file.
$android = 'apps/android/app/src/main'
$windows = 'apps/windows/Dayplify'
$rowSource = "$windows/Tasks/TaskRows.cs"
$appleRowSource = 'apps/apple/Sources/App/Tasks/TaskRow.swift'
# Only Windows and Apple render a text glyph as the decorative divider.
$hintSeparator = '^\s*private const string TaskHintSeparator\s*=\s*"∙";\s*$'
$appleSeparator = '^\s*Text\(verbatim: "・"\)\.fixedSize\(\)\.accessibilityHidden\(true\)\s*$'
$allowed = @{
    "$android/res/values/strings.xml"    = '<string name="version_info">Version %1\$s · %2\$s</string>'
    "$android/res/values-zh/strings.xml" = '<string name="version_info">版本 %1\$s · %2\$s</string>'
    "$android/java/com/wxriw/dayplify/ui/settings/SettingsScreen.kt" = '"\$name \$version · \$platform"'
    'apps/apple/Sources/App/Settings/SettingsView.swift' = 'return version .*" · \\\(platform\)"'
    "$windows/SettingsPage.xaml.cs" = '(VersionLabel\.Text|VersionInfo) = .*version\)?\} · \{platform\}"'
    $rowSource = '"\{size\} · \{type\}"|' + $hintSeparator
    $appleRowSource = $appleSeparator
    "$windows/Dayplify.csproj" = '<Description>Dayplify · Simplify your day</Description>'
    "$windows/Assets/MicrosoftCallback.html" = '<title>@title@ · Dayplify</title>'
}
foreach ($page in 'admin.js', 'account/account.js', 'tasks/web.js') {
    $allowed["crates/server/web/$page"] = 'document\.title = "Dayplify · " \+ t\('
}
foreach ($page in 'index.html', 'account/index.html', 'tasks/index.html') {
    $allowed["crates/server/web/$page"] = '<title>Dayplify · [^<]+</title>'
}

function Test-DayplifyCopyLine([string]$file, [string]$line) {
    if ($file.EndsWith('.md')) {
        # The glossary names the characters. Navigation links use only U+00B7.
        if ($file -ceq 'docs/terminology.md') { $line = $line.Replace('`·`', '').Replace('`∙`', '').Replace('`・`', '') }
        if ($line -match '^\[[^\]]+\]\([^)]+\)( · \[[^\]]+\]\([^)]+\))+$') { return $true }
    }
    if (!$dot.IsMatch($line)) { return $true }
    return $allowed.ContainsKey($file) -and $line -cmatch $allowed[$file] -and $dot.Matches($line).Count -eq 1
}

$metadata = '$"{size} · {type}"'
$separator = 'private const string TaskHintSeparator = "∙";'
if (!(Test-DayplifyCopyLine $rowSource $metadata)) { throw 'File size and type should be allowed.' }
if (!(Test-DayplifyCopyLine $rowSource $separator) -or (Test-DayplifyCopyLine "$windows/Ui.cs" $separator)) {
    throw 'The decorative separator belongs only to the Windows task row.'
}
$appleDivider = 'Text(verbatim: "・").fixedSize().accessibilityHidden(true)'
if (!(Test-DayplifyCopyLine $appleRowSource $appleDivider) -or
    (Test-DayplifyCopyLine 'apps/apple/Sources/App/Settings/SettingsView.swift' $appleDivider) -or
    (Test-DayplifyCopyLine $appleRowSource 'Text(verbatim: "・")') -or
    (Test-DayplifyCopyLine $appleRowSource 'Text("今天・备注")')) {
    throw 'Only the decorative Apple task divider may use U+30FB.'
}
foreach ($sample in '已同步 · 12:30', 'a·b', 'a &middot; b', '&#183;', '&#xB7;', '\u00b7', '\u{B7}', '\00b7 ',
    '今天 ∙ 提醒', '&#8729;', '&#x2219;', '\u2219', '\U00002219', '\u{2219}', '\x2219', '\002219 ',
    '今天・提醒', '&#12539;', '&#x30fb;', '\u30FB', '\U000030fb', '\u{30FB}', '\x30fb', '\0030fb ',
    'private const string TaskHintSeparator = "·";', 'string.Join(" ∙ ", labels)',
    ($metadata + ' + " · " + action'), ($separator + ' // ∙')) {
    if (Test-DayplifyCopyLine $rowSource $sample) { throw "Missed separator in $sample" }
}

function Test-DayplifyPunctuation([string]$file, [string]$line) {
    # Backticks delimit code in Markdown but may wrap UI text in JavaScript.
    if ($file.EndsWith('.md')) { $line = $line -replace '`[^`]+`|\]\([^)]+\)', '' }
    # A URL can have a Chinese path followed by an ASCII query delimiter.
    $prose = $line -replace 'https?://[^\s"<>。，]+', ''
    return !$punctuation.IsMatch($prose)
}

foreach ($sample in '删除任务?', '搜索任务 (Ctrl + F)', '组任务(共 1 个)', '8–128 个字符',
    ([char]0x300c + '任务' + [char]0x300d), '点击\u300c刷新\u300d', '&#12302;', '&#x300F;', '\u{300C}') {
    if (Test-DayplifyPunctuation 'web.js' $sample) { throw "Missed Chinese punctuation in $sample" }
}
foreach ($sample in '删除“{0}”吗？', '任务（共 1 个）', '发票.txt', '[设置](#设置)', 'Use 8–128 characters.',
    '用 `报告(1).txt` 测试。', 'https://example.org/旅行?query=机票', 'Write ranges with 至.') {
    if (!(Test-DayplifyPunctuation 'guide.md' $sample)) { throw "Unexpected punctuation match in $sample" }
}

$issues = foreach ($file in $files) {
    if ($file -notmatch '\.(cs|csproj|xaml|resx|kt|kts|java|xml|swift|strings|stringsdict|xcstrings|plist|rs|html|css|[cm]?[jt]sx?|json|md)$') { continue }
    if ($file -match '/(test|tests|androidTest|[^/]+\.Tests)/') { continue }
    $path = Join-Path $root $file
    if (!(Test-Path -LiteralPath $path -PathType Leaf)) { continue }
    foreach ($hit in Select-String -LiteralPath $path -Pattern $punctuation, $dot -Encoding UTF8) {
        if (!(Test-DayplifyPunctuation $file $hit.Line)) { "${file}:$($hit.LineNumber) - Simplified Chinese punctuation" }
        if (!(Test-DayplifyCopyLine $file $hit.Line)) { "${file}:$($hit.LineNumber) - dot separator" }
    }
}
if ($issues) {
    throw "Check punctuation and separators against docs/terminology.md.`n$($issues -join [Environment]::NewLine)"
}
# Check the rendering site too. Leaving an unused constant must not pass.
$rows = Get-Content -LiteralPath (Join-Path $root $rowSource) -Raw -Encoding UTF8
if ($rows -cnotmatch "(?m)$hintSeparator" -or $rows -cnotmatch '\bText\s*=\s*TaskHintSeparator\b') {
    throw 'Windows task hints must render U+2219 as a separate text element.'
}
$window = [xml](Get-Content -LiteralPath (Join-Path $root "$windows/MainWindow.xaml") -Raw -Encoding UTF8)
$hints = $window.SelectSingleNode('//*[local-name()="TaskHintPanel"]')
if (!$hints -or $hints.SelectSingleNode('.//@Background | .//*[@Property="Background"]')) {
    throw 'Keep the Windows task hint panel and its styles free of tag backgrounds.'
}

# Scope style checks to the hints. Selection and card backgrounds are unrelated.
$appleRows = Get-Content -LiteralPath (Join-Path $root $appleRowSource) -Raw -Encoding UTF8
$appleHints = [regex]::Match($appleRows, '(?ms)^    private var metadata:.*?^    \}').Value
$appleHintStyle = [regex]::Match($appleRows, '(?ms)^    func taskHint\(\).*?^    \}').Value
if ($appleHintStyle -cnotmatch "(?m)$appleSeparator" -or $appleHints -cnotmatch '\.taskHint\(' -or
    $appleRows -cnotmatch 'TaskMetadataLayout\([^\n]+\s*\.clipped\(' -or
    ($appleHints + $appleHintStyle) -match '\.(background|taskTag)\(') {
    throw 'Apple task hints must clip the decorative U+30FB at line starts and have no tag backgrounds.'
}
$androidScreen = Get-Content -LiteralPath (Join-Path $root "$android/java/com/wxriw/dayplify/ui/tasks/HomeScreen.kt") -Raw -Encoding UTF8
$androidHints = [regex]::Match($androidScreen, '(?ms)^internal fun TaskMetadata\(.*?^\}').Value
if ($androidScreen -cnotmatch '(?m)^\s*TaskMetadata\(' -or
    $androidHints -cnotmatch '\bdrawCircle\(' -or $androidHints -cnotmatch '\.clipToBounds\(' -or
    $androidHints -match '\.background\(|\bTaskTag\(') {
    throw 'Android task hints must draw circles in the gaps, clip at line starts and have no tag backgrounds.'
}
$webStyles = Get-Content -LiteralPath (Join-Path $root 'crates/server/web/tasks/web.css') -Raw -Encoding UTF8
if ($webStyles -notmatch '\.meta\s*\{[^}]*overflow:\s*(clip|hidden)' -or
    $webStyles -notmatch '\.meta\s*>\s*span\s*\+\s*span::before\s*\{[^}]*content:\s*""' -or
    $webStyles -match '\.meta\b(?![^{]*::before)[^{]*\{[^}]*\bbackground(-color)?\s*:') {
    throw 'Web task hints must clip empty CSS dividers at line starts and have no tag backgrounds.'
}
Write-Output 'PASS UI and documentation dot separators (U+00B7, U+2219, U+30FB)'
Write-Output 'PASS Simplified Chinese punctuation in UI and documentation'
