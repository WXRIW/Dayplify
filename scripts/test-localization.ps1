# Check the language catalogs without an SDK, simulator, or personal workspace.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$labels = [hashtable]::new([StringComparer]::Ordinal)

function Read-DayplifyCatalog([string]$file) {
    $catalog = [hashtable]::new([StringComparer]::Ordinal)
    $source = Get-Content -LiteralPath (Join-Path $root $file) -Raw -Encoding UTF8
    if ($file.EndsWith('.strings')) {
        foreach ($line in $source -split '\r?\n') {
            if (!$line.Trim() -or $line.TrimStart().StartsWith('//')) { continue }
            if ($line -cnotmatch '^"((?:\\.|[^"\\])*)"\s*=\s*"((?:\\.|[^"\\])*)";\s*$') {
                throw "Check string in $file - $line"
            }
            $catalog.Add($Matches[1], $Matches[2])
        }
    } elseif ($file.EndsWith('.resx')) {
        foreach ($entry in ([xml]$source).root.data) {
            $catalog.Add($entry.name, $entry.value)
        }
    } else {
        $xml = ([xml]$source).resources
        foreach ($entry in $xml.string) {
            if ($entry.translatable -ne 'false') { $catalog.Add($entry.name, $entry.InnerText) }
        }
        foreach ($entry in $xml.plurals) {
            $other = $entry.SelectSingleNode('item[@quantity="other"]')
            if (!$other) { throw "No default plural for $($entry.name)" }
            $one = $entry.SelectSingleNode('item[@quantity="one"]')
            if (!$one -and $file.EndsWith('/values/strings.xml')) { throw "No English singular for $($entry.name)" }
            foreach ($item in $entry.item) {
                if (!$item.InnerText.Trim() -or (Get-DayplifySlots $item.InnerText) -cne (Get-DayplifySlots $other.InnerText)) {
                    throw "Inconsistent plural formats for $($entry.name) in $file"
                }
            }
            # Chinese uses "other" for 1 as well. Check both displayed forms.
            $catalog.Add("plurals/$($entry.name).one", ($one ?? $other).InnerText)
            $catalog.Add("plurals/$($entry.name).other", $other.InnerText)
        }
    }
    if (!$catalog.Count) { throw "Empty catalog in $file" }
    return $catalog
}

function Get-DayplifySlots([string]$value) {
    $formats = [regex]::Matches($value, '\{\d+\}|%(?:\d+\$)?[sd@]|\$\{\w+\}')
    return ($formats | ForEach-Object { $_.Value } | Sort-Object) -join ','
}

function Test-DayplifyPair([string]$base, [string]$local, [string]$platform) {
    $en = Read-DayplifyCatalog $base
    $zh = Read-DayplifyCatalog $local
    foreach ($key in $en.Keys) {
        if (!$zh.ContainsKey($key) -or !$en[$key] -or !$zh[$key]) { throw "Missing text for $key in $base or $local" }
        if ((Get-DayplifySlots $en[$key]) -cne (Get-DayplifySlots $zh[$key])) { throw "Format mismatch for $key in $local" }
        if ($en[$key] -match '[\u3400-\u9fff]') { throw "Check the English translation of $key in $base" }
        if ($platform) { $labels.Add("$platform.$key", @($zh[$key], $en[$key])) }
    }
    foreach ($key in $zh.Keys) {
        if (!$en.ContainsKey($key)) { throw "Missing $key in $base" }
    }
    $count = $en.Count - @($en.Keys | Where-Object { $_ -clike 'plurals/*.one' }).Count
    Write-Output "PASS $base ($count keys)"
}

Test-DayplifyPair 'apps/windows/Dayplify/Strings.resx' 'apps/windows/Dayplify/Strings.zh-CN.resx' 'Windows'
$android = 'apps/android/app/src/main/res'
Test-DayplifyPair "$android/values/strings.xml" "$android/values-zh/strings.xml" 'Android'
foreach ($target in @('Sources/Shared/Localizable', 'Sources/iOS/AppShortcuts', 'Extensions/Widget/InfoPlist')) {
    $folder, $table = $target -split '/(?=[^/]+$)'
    $platform = if ($table -eq 'Localizable') { 'Apple' }
    Test-DayplifyPair "apps/apple/$folder/en.lproj/$table.strings" "apps/apple/$folder/zh-Hans.lproj/$table.strings" $platform
}

# Web catalogs are literal [English, Chinese] pairs. Inspect the declarations
# without executing any JavaScript or requiring Node on a clean checkout.
foreach ($file in 'admin.js', 'account/account.js', 'tasks/web.js') {
    $platform = switch ($file) {
        'admin.js' { 'Web.admin' }
        'account/account.js' { 'Web.account' }
        'tasks/web.js' { 'Web' }
    }
    $path = Join-Path $root "crates/server/web/$file"
    $source = Get-Content -LiteralPath $path -Raw -Encoding UTF8
    $html = Get-Content -LiteralPath (Join-Path (Split-Path -Parent $path) 'index.html') -Raw -Encoding UTF8
    $catalog = [regex]::Match($source, '(?s)const strings\s*=\s*\{(.*?)\};').Groups[1].Value
    $entries = [regex]::Matches($catalog, '(?m)^\s*(\w+):\s*\[\s*"((?:[^"\\]|\\.)*)"\s*,\s*"((?:[^"\\]|\\.)*)"\s*\]')
    if (!$entries.Count -or $entries.Count -ne [regex]::Matches($catalog, '(?m)^\s*\w+:').Count) {
        throw "Expected a pair of translations for every key in $file"
    }
    $keys = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($entry in $entries) {
        $key = $entry.Groups[1].Value
        $en = $entry.Groups[2].Value
        $zh = $entry.Groups[3].Value
        if (!$keys.Add($key) -or !$en.Trim() -or !$zh.Trim()) { throw "Duplicate or empty key $key in $file" }
        $labels.Add("$platform.$key", @($zh, $en))
        $left = ([regex]::Matches($en, '\{\w+\}').Value | Sort-Object) -join ','
        $right = ([regex]::Matches($zh, '\{\w+\}').Value | Sort-Object) -join ','
        if ($left -cne $right) { throw "Format mismatch for $key in $file" }
    }
    foreach ($ref in [regex]::Matches($html, 'data-(?:text|placeholder|label|tip)="(\w+)"') +
        [regex]::Matches($source, '\b(?:t|format)\("(\w+)"')) {
        if (!$keys.Contains($ref.Groups[1].Value)) { throw "Missing translation for $($ref.Value) in $file" }
    }
    Write-Output "PASS crates/server/web/$file ($($keys.Count) keys)"
}

# Preserve the order of arguments when comparing native formatting conventions.
# The per-catalog checks above still validate the original format specifiers.
function Get-DayplifyWording([string]$text, [string]$platform) {
    switch ($platform) {
        'Android' {
            $index = 0
            $text = $text -creplace '%(?:(\d+)\$)?[sd]', {
                $position = if ($_.Groups[1].Success) { [int]$_.Groups[1].Value - 1 } else { ($index++) }
                "{$position}"
            }
        }
        'Apple' {
            $index = 0
            $text = $text -creplace '%@', { '{' + ($index++) + '}' }
        }
        # WinUI wraps the Chinese empty-state hints at the comma.
        'Windows' { $text = $text -replace '，\r?\n', '，' }
    }
    return $text -replace '\r?\n', '\n'
}

# The glossary is also the key map. Compare only named controls, never whole
# catalogs by substring (a backup manifest and a task list are different).
$platforms = 'Windows', 'Android', 'Apple', 'Web'
$checked = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
$glossary = 'docs/terminology.md'
$coreSource = Get-Content -LiteralPath (Join-Path $root 'crates/core/src/language.rs') -Raw -Encoding UTF8
$diagnostics = $false
foreach ($line in Get-Content -LiteralPath (Join-Path $root $glossary) -Encoding UTF8) {
    if ($line.StartsWith('| 简体中文 |')) {
        $diagnostics = $line -ceq '| 简体中文 | English |'
        continue
    }
    if (!$line.StartsWith('|') -or $line.StartsWith('| ---')) { continue }
    $cells = ($line.Trim('|') -split '\|').Trim()
    $columns = if ($diagnostics) { 2 } else { 6 }
    if ($cells.Count -ne $columns -or $cells -contains '' -or !$line.EndsWith('|')) {
        throw "Invalid terminology row in $glossary - $line"
    }
    if ($diagnostics) {
        # Only fixed display messages, never user data or import proof keys.
        $id = "Core.$($cells[0])"
        if (!$checked.Add($id)) { throw "Duplicate key $id in $glossary" }
        $pattern = '(?m)^\s*"{0}"\s*=>\s*(?:\{{\s*)?"{1}"' -f [regex]::Escape($cells[0]), [regex]::Escape($cells[1])
        if ($coreSource -cnotmatch $pattern) { throw "Terminology mismatch for $id in crates/core/src/language.rs" }
        continue
    }
    $before = $checked.Count
    for ($i = 0; $i -lt $platforms.Count; $i++) {
        $platform = $platforms[$i]
        if ($cells[2 + $i] -ceq '-') { continue }
        # Some Apple keys are entire sentences containing commas.
        foreach ($key in $cells[2 + $i] -split '\s*<br>\s*') {
            $id = "$platform.$key"
            if (!$checked.Add($id)) { throw "Duplicate key $id in $glossary" }
            if (!$labels.ContainsKey($id)) { throw "Missing resource $id referenced by $glossary" }
            $zh = Get-DayplifyWording $labels[$id][0] $platform
            $en = Get-DayplifyWording $labels[$id][1] $platform
            # Apple uses title case for many actions and menu labels.
            $case = if ($platform -eq 'Apple') { [StringComparison]::OrdinalIgnoreCase } else { [StringComparison]::Ordinal }
            if (!$zh.Equals($cells[0], [StringComparison]::Ordinal) -or !$en.Equals($cells[1], $case)) {
                throw "Terminology mismatch for $id - expected '$($cells[0])' / '$($cells[1])' in $glossary, found '$zh' / '$en'"
            }
        }
    }
    if ($checked.Count -eq $before) { throw "No resource keys in $glossary - $line" }
}
if (!$checked.Count) { throw "Empty glossary in $glossary" }
Write-Output "PASS $glossary ($($checked.Count) bilingual labels)"
& "$PSScriptRoot/test-ui-copy.ps1"
