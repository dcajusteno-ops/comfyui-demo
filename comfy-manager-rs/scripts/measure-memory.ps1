param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [int]$WarmupSeconds = 12,
    [int]$SampleCount = 3,
    [int]$SampleIntervalSeconds = 2,
    [switch]$KeepOpen
)

$ErrorActionPreference = "Stop"
$start = Get-Date
$proc = Start-Process -FilePath $Exe -PassThru
$processName = [System.IO.Path]::GetFileNameWithoutExtension($Exe)
Start-Sleep -Seconds $WarmupSeconds

function Get-ChildWebViews([datetime]$since) {
    Get-Process -Name "msedgewebview2" -ErrorAction SilentlyContinue | Where-Object {
        try { $_.StartTime -ge $since } catch { $false }
    }
}

function Get-PrivateWorkingSetMB([string]$processPattern) {
    try {
        $samples = (Get-Counter "\Process($processPattern)\Working Set - Private" -ErrorAction Stop).CounterSamples
        $sum = ($samples | Measure-Object CookedValue -Sum).Sum
        if ($null -eq $sum) { return 0 }
        return [math]::Round($sum / 1MB, 1)
    } catch {
        return $null
    }
}

$rows = @()
for ($i = 1; $i -le $SampleCount; $i++) {
    $hostProc = Get-Process -Id $proc.Id -ErrorAction SilentlyContinue
    if (-not $hostProc) { break }
    $webviews = @(Get-ChildWebViews $start)

    $hostWs = [math]::Round($hostProc.WorkingSet64 / 1MB, 1)
    $hostPrivate = [math]::Round($hostProc.PrivateMemorySize64 / 1MB, 1)
    $wvWs = [math]::Round((($webviews | Measure-Object WorkingSet64 -Sum).Sum) / 1MB, 1)
    $wvPrivate = [math]::Round((($webviews | Measure-Object PrivateMemorySize64 -Sum).Sum) / 1MB, 1)
    if ($null -eq $wvWs) { $wvWs = 0 }
    if ($null -eq $wvPrivate) { $wvPrivate = 0 }

    $hostPrivateWs = Get-PrivateWorkingSetMB $processName
    $wvPrivateWs = $null
    if ($webviews.Count -gt 0) {
        $wvPrivateWs = Get-PrivateWorkingSetMB "msedgewebview2*"
    }

    $rows += [pscustomobject]@{
        Sample            = $i
        HostWS_MB         = $hostWs
        HostPrivateWS_MB  = $hostPrivateWs
        HostPrivate_MB    = $hostPrivate
        WebViewCount      = $webviews.Count
        WebViewWS_MB      = $wvWs
        WebViewPrivateWS_MB = $wvPrivateWs
        WebViewPrivate_MB = $wvPrivate
        TotalWS_MB        = [math]::Round($hostWs + $wvWs, 1)
        TotalPrivateWS_MB = if ($null -ne $hostPrivateWs -and $null -ne $wvPrivateWs) { [math]::Round($hostPrivateWs + $wvPrivateWs, 1) } elseif ($null -ne $hostPrivateWs) { $hostPrivateWs } else { $null }
    }
    Start-Sleep -Seconds $SampleIntervalSeconds
}

$rows | Format-Table -AutoSize

if (-not $KeepOpen) {
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 600
    Get-ChildWebViews $start | ForEach-Object { Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue }
}
