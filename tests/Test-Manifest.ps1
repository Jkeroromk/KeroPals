# Inspect the packaged PE without running it. A failed GNU resource merge can
# leave a second manifest behind the resource tree visible to FindResource.
param([Parameter(Mandatory)][string]$Executable)
$ErrorActionPreference = 'Stop'
$exe = Get-Item -LiteralPath $Executable
$bytes = [IO.File]::ReadAllBytes($exe.FullName)
function Read-Word([int]$offset) { [BitConverter]::ToUInt16($bytes, $offset) }
function Read-Dword([int]$offset) { [BitConverter]::ToUInt32($bytes, $offset) }

$pe = Read-Dword 60
if ((Read-Dword $pe) -ne 0x4550 -or (Read-Word ($pe + 4)) -ne 0x8664) { throw 'Expected Windows x64 PE' }
$sections = $pe + 24 + (Read-Word ($pe + 20))
$start = 0
for ($i = 0; $i -lt (Read-Word ($pe + 6)); $i++) {
    $section = $sections + 40 * $i
    if ([Text.Encoding]::ASCII.GetString($bytes, $section, 8).TrimEnd([char]0) -eq '.rsrc') {
        if ($start) { throw 'Duplicate PE resource section' }
        $rva = Read-Dword ($section + 12)
        $size = Read-Dword ($section + 16)
        $start = Read-Dword ($section + 20)
    }
}
if (!$start) { throw 'Missing PE resources' }
$raw = [Text.Encoding]::UTF8.GetString($bytes, $start, $size)
if ([regex]::Matches($raw, '<assembly\s').Count -ne 1) { throw 'Expected exactly one embedded application manifest' }

function Get-ResourceEntries([int]$directory) {
    $count = (Read-Word ($directory + 12)) + (Read-Word ($directory + 14))
    for ($i = 0; $i -lt $count; $i++) {
        $entry = $directory + 16 + 8 * $i
        $target = Read-Dword ($entry + 4)
        [pscustomobject]@{ Id = Read-Dword $entry; Address = $start + ($target -band 0x7fffffff); IsDirectory = $target -gt 0x7fffffff }
    }
}
$types = @(Get-ResourceEntries $start)
if (14 -notin $types.Id -or 16 -notin $types.Id) { throw 'Missing application icon or version information' }
$manifest = @($types | Where-Object Id -eq 24)
if ($manifest.Count -ne 1 -or !$manifest[0].IsDirectory) { throw 'Invalid RT_MANIFEST resource directory' }
$names = @(Get-ResourceEntries $manifest[0].Address)
if ($names.Count -ne 1 -or $names[0].Id -ne 1 -or !$names[0].IsDirectory) { throw 'Expected RT_MANIFEST #1' }
$languages = @(Get-ResourceEntries $names[0].Address)
if ($languages.Count -ne 1 -or $languages[0].IsDirectory) { throw 'Expected one manifest language' }
$data = $languages[0].Address
$offset = $start + (Read-Dword $data) - $rva
$length = Read-Dword ($data + 4)
[xml]$xml = [Text.Encoding]::UTF8.GetString($bytes, $offset, $length).Trim([char]0, [char]0xfeff)
$level = $xml.GetElementsByTagName('requestedExecutionLevel', 'urn:schemas-microsoft-com:asm.v3')
$controls = $xml.GetElementsByTagName('assemblyIdentity', 'urn:schemas-microsoft-com:asm.v1')
$paths = $xml.GetElementsByTagName('longPathAware', 'http://schemas.microsoft.com/SMI/2016/WindowsSettings')
if ($level.Count -ne 1 -or $level[0].level -ne 'asInvoker' -or $level[0].uiAccess -ne 'false') { throw 'Unexpected application privileges' }
if ($controls[0].name -ne 'Microsoft.Windows.Common-Controls' -or $controls[0].version -ne '6.0.0.0') { throw 'Expected Common Controls v6' }
if ($paths[0].InnerText -ne 'true') { throw 'Missing long path support' }
$version = (Get-Content -LiteralPath "$PSScriptRoot/../src-tauri/tauri.conf.json" -Raw | ConvertFrom-Json).version
if ($exe.VersionInfo.ProductVersion -notin @($version, "$version.0")) { throw "Expected product version $version" }
Write-Output "Windows x64 $version verified: one RT_MANIFEST #1, Common Controls v6, asInvoker, uiAccess=false, long paths, icon and version."
