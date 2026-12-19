param(
    [string]$Executable = (Join-Path $PSScriptRoot '..\target\release\lumio-runtime.exe')
)

$ErrorActionPreference = 'Stop'
$Executable = (Resolve-Path -LiteralPath $Executable).Path
$limit = 180000000
$overBudget = $false

foreach ($framework in @('vue', 'react')) {
    $stdout = [System.IO.Path]::GetTempFileName()
    $stderr = [System.IO.Path]::GetTempFileName()
    $process = $null

    try {
        $process = Start-Process -FilePath $Executable -ArgumentList @($framework, '--benchmark') `
            -RedirectStandardOutput $stdout -RedirectStandardError $stderr -PassThru
        $clock = [System.Diagnostics.Stopwatch]::StartNew()
        $idleWorkingSet = 0L
        $peakWorkingSet = 0L
        $peakPrivateBytes = 0L
        $finished = $false

        while ($clock.Elapsed.TotalSeconds -lt 25) {
            $process.Refresh()
            if ($process.HasExited) {
                throw "$framework exited early. $(Get-Content -LiteralPath $stderr -Raw)"
            }
            $peakWorkingSet = [Math]::Max($peakWorkingSet, $process.PeakWorkingSet64)
            $peakPrivateBytes = [Math]::Max($peakPrivateBytes, $process.PrivateMemorySize64)
            $progress = Get-Content -LiteralPath $stdout -Raw
            if ($progress -notmatch 'benchmark loaded') {
                $idleWorkingSet = $process.WorkingSet64
            }
            if ($progress -match 'benchmark finished') {
                $finished = $true
                break
            }
            Start-Sleep -Milliseconds 100
        }
        if (!$finished) {
            throw "$framework did not finish the benchmark. $(Get-Content -LiteralPath $stderr -Raw)"
        }

        [PSCustomObject]@{
            Framework = $framework
            IdleWorkingSetMB = [Math]::Round($idleWorkingSet / 1000000, 1)
            PeakWorkingSetMB = [Math]::Round($peakWorkingSet / 1000000, 1)
            PeakSampledPrivateMB = [Math]::Round($peakPrivateBytes / 1000000, 1)
            Passed = $peakWorkingSet -lt $limit
        }
        if ($peakWorkingSet -ge $limit) {
            $overBudget = $true
        }
    } finally {
        if ($null -ne $process) {
            if (!$process.HasExited) {
                if (!$process.CloseMainWindow() -or !$process.WaitForExit(3000)) {
                    $process.Kill()
                    $process.WaitForExit()
                }
            }
            $process.Dispose()
        }
        Remove-Item -LiteralPath $stdout, $stderr
    }
}
if ($overBudget) {
    throw 'At least one application exceeded the 180 MB working-set limit.'
}
