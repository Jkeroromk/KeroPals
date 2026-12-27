# Local Windows integration test. Run from a normal user session with the
# companion, docking and wallpaper enabled, settings minimized and Claude closed.
# Supply a test-only WebView2 SDK directory with its x64 loader and Core DLL.
param([Parameter(Mandatory)][string]$WebView2)
$ErrorActionPreference='Stop'
if(Get-Process -Name Claude -ErrorAction SilentlyContinue){throw 'Close the other Claude instance before this fixture.'}
$app=Get-Process -Name kero-pals
if(@($app).Count -ne 1){throw 'Expected a single Kero Pals instance'}
$dir=Join-Path ([IO.Path]::GetTempPath()) 'KeroPals-DesktopFixture'
New-Item -ItemType Directory -Force -Path $dir |Out-Null
foreach($name in 'Microsoft.Web.WebView2.Core.dll','WebView2Loader.dll'){
    Copy-Item -LiteralPath (Join-Path $WebView2 $name) -Destination $dir
}
$fx="$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
$wpf="$fx\WPF"
$refs=@('System.Windows.Forms.dll','System.Drawing.dll',"$wpf\UIAutomationClient.dll",
    "$wpf\UIAutomationTypes.dll","$wpf\WindowsBase.dll","$dir\Microsoft.Web.WebView2.Core.dll")
$references=$refs|ForEach-Object {"/reference:$_"}
& "$fx\csc.exe" /nologo /platform:x64 /target:exe @references /codepage:65001 "/out:$dir\Claude.exe" "$PSScriptRoot\DesktopFixture.cs"
if($LASTEXITCODE){throw 'Failed to compile DesktopFixture'}
$items=Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" |
    Select-Object ProcessId,ParentProcessId
$ids=@($app.Id)
while($true){
    $extra=@($items | Where-Object {$_.ParentProcessId -in $ids -and $_.ProcessId -notin $ids} |
        ForEach-Object ProcessId)
    if(!$extra){break}
    $ids+=$extra
}
& "$dir\Claude.exe" @ids
if($LASTEXITCODE){throw 'Desktop benchmark failed'}
