# Compare release builds after letting each settle with the same scene and size.
# Only count Kero Pals and its own WebView2 children, never the host app.
param([int]$Seconds=15,[string]$Scenario='tray')
$ErrorActionPreference='Stop'
$app=Get-Process -Name kero-pals
if(@($app).Count -ne 1){throw 'Expected a single Kero Pals instance'}
$items=Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" |
    Select-Object ProcessId,ParentProcessId
$ids=@($app.Id)
while($true){
    $extra=@($items | Where-Object {$_.ParentProcessId -in $ids -and $_.ProcessId -notin $ids} |
        ForEach-Object ProcessId)
    if(!$extra){break}
    $ids+=$extra
}
$timer=[Diagnostics.Stopwatch]::StartNew()
$start=Get-Process -Id $ids | Select-Object CPU,Id
Start-Sleep -Seconds $Seconds
$finish=Get-Process -Id $ids
$elapsed=$timer.Elapsed.TotalSeconds
$native=(($finish | Where-Object Id -eq $app.Id).CPU-($start | Where-Object Id -eq $app.Id).CPU)
$total=(($finish | Measure-Object CPU -Sum).Sum-($start | Measure-Object CPU -Sum).Sum)
[pscustomobject]@{
    Scenario=$Scenario
    Seconds=[math]::Round($elapsed,1)
    Processes=$ids.Count
    NativeCores=[math]::Round($native/$elapsed,3)
    BrowserCores=[math]::Round(($total-$native)/$elapsed,3)
    CPUPercent=[math]::Round(100*$total/$elapsed/[Environment]::ProcessorCount,2)
    PrivateMiB=[math]::Round(($finish | Measure-Object PrivateMemorySize64 -Sum).Sum/1MB,1)
    # Includes shared pages once per process. Do not compare this with private commit.
    SumWorkingSetMiB=[math]::Round(($finish | Measure-Object WorkingSet64 -Sum).Sum/1MB,1)
    Handles=($finish | Measure-Object HandleCount -Sum).Sum
}
