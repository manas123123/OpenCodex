[CmdletBinding()]
param(
    [Parameter(Mandatory)][int]$RootProcessId,
    [ValidateRange(1, 300)][int]$Seconds = 10,
    [string]$Scenario = 'idle'
)

$ErrorActionPreference = 'Stop'
function Get-TreeSample {
    $all = Get-CimInstance Win32_Process
    $ids = [System.Collections.Generic.List[int]]::new()
    $ids.Add($RootProcessId)
    for ($i = 0; $i -lt $ids.Count; $i++) {
        $parent = $ids[$i]
        foreach ($child in $all.Where({ $_.ParentProcessId -eq $parent })) {
            if (!$ids.Contains([int]$child.ProcessId)) { $ids.Add([int]$child.ProcessId) }
        }
    }
    $sample = @{}
    foreach ($p in $all.Where({ $ids.Contains([int]$_.ProcessId) })) {
        $sample[[int]$p.ProcessId] = $p
    }
    if (!$sample.ContainsKey($RootProcessId)) { throw "Root process $RootProcessId is unavailable" }
    $sample
}

$clock = [Diagnostics.Stopwatch]::StartNew()
$start = Get-TreeSample
$startTime = $clock.Elapsed.TotalSeconds
Start-Sleep -Seconds $Seconds
$end = Get-TreeSample
$elapsed = $clock.Elapsed.TotalSeconds - $startTime
$logicalProcessors = [Environment]::ProcessorCount
$rows = foreach ($p in $end.Values) {
    $previous = $start[[int]$p.ProcessId]
    $stable = $null -ne $previous -and $p.CreationDate -eq $previous.CreationDate
    [pscustomobject]@{
        pid = $p.ProcessId
        name = $p.Name
        frontend = $p.ProcessId -eq $RootProcessId
        privateBytes = [uint64]$p.PrivatePageCount
        workingSetBytes = [uint64]$p.WorkingSetSize
        cpuPercentMachine = if ($stable) {
            $cpuSeconds = (($p.KernelModeTime + $p.UserModeTime) - ($previous.KernelModeTime + $previous.UserModeTime)) / 1e7
            [Math]::Round($cpuSeconds * 100 / ($elapsed * $logicalProcessors), 3)
        }
        readBytes = if ($stable) { [uint64]($p.ReadTransferCount - $previous.ReadTransferCount) }
        writtenBytes = if ($stable) { [uint64]($p.WriteTransferCount - $previous.WriteTransferCount) }
    }
}

[pscustomobject]@{
    scenario = $Scenario
    elapsedSeconds = [Math]::Round($elapsed, 3)
    executableBytes = if ($end[$RootProcessId].ExecutablePath) { (Get-Item -LiteralPath $end[$RootProcessId].ExecutablePath).Length }
    processSetChanged = @($rows | Where-Object { $null -eq $_.cpuPercentMachine }).Count -gt 0 -or $start.Count -ne $end.Count
    frontend = $rows | Where-Object frontend
    fullTree = [pscustomobject]@{
        privateBytes = ($rows | Measure-Object privateBytes -Sum).Sum
        workingSetBytes = ($rows | Measure-Object workingSetBytes -Sum).Sum
        cpuPercentMachine = ($rows | Measure-Object cpuPercentMachine -Sum).Sum
        readBytes = ($rows | Measure-Object readBytes -Sum).Sum
        writtenBytes = ($rows | Measure-Object writtenBytes -Sum).Sum
    }
    processes = @($rows | Sort-Object pid)
} | ConvertTo-Json -Depth 5
