$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location $repoRoot
$compiler = Join-Path $repoRoot 'target\debug\lama.exe'
if (-not (Test-Path $compiler)) {
    cargo build --offline
    if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
}

$outputRoot = Join-Path $repoRoot 'target\macro-bench'
[System.IO.Directory]::CreateDirectory($outputRoot) | Out-Null

function Invoke-CapturedProcess {
    param([string]$FilePath, [string[]]$Arguments)

    $startInfo = New-Object System.Diagnostics.ProcessStartInfo
    $startInfo.FileName = $FilePath
    $startInfo.Arguments = ($Arguments | ForEach-Object {
        if ($_ -match '[\s"]') { '"' + $_.Replace('"', '\"') + '"' } else { $_ }
    }) -join ' '
    $startInfo.UseShellExecute = $false
    $startInfo.CreateNoWindow = $true
    $startInfo.RedirectStandardOutput = $true
    $startInfo.RedirectStandardError = $true

    $process = New-Object System.Diagnostics.Process
    $process.StartInfo = $startInfo
    [void]$process.Start()
    $stdoutTask = $process.StandardOutput.ReadToEndAsync()
    $stderrTask = $process.StandardError.ReadToEndAsync()
    if (-not $process.WaitForExit(300000)) {
        $process.Kill()
        throw "Timed out running $FilePath $($startInfo.Arguments)"
    }
    $process.WaitForExit()
    [pscustomobject]@{
        ExitCode = $process.ExitCode
        Stdout = $stdoutTask.Result
        Stderr = $stderrTask.Result
    }
}

function Get-PipelineMilliseconds {
    param([string]$Text)
    $timingLine = ($Text -split "`r?`n" | Where-Object { $_ -match '^\s*\{.*"total_ms"' } | Select-Object -Last 1)
    if (-not $timingLine) { throw "Compiler timing JSON was not found in output: $Text" }
    return [double](($timingLine | ConvertFrom-Json).total_ms)
}

$workloads = @{}
$workloads['value-tail'] = @{
    Macro = @'
import std::fmt::*;
macro double_val(value: int32) -> int32 {
    return in { value * 2 }
}
fn main() -> int32 {
    println("VALUE: ", double_val(21));
    return 0;
}
'@
    Manual = @'
import std::fmt::*;
fn main() -> int32 {
    println("VALUE: ", 21 * 2);
    return 0;
}
'@
    Expected = "VALUE: 42"
}
$workloads['setup-value-tail'] = @{
    Macro = @'
import std::fmt::*;
macro double_after_setup(value: int32) -> int32 {
    return in {
        int32 $intermediate = value + 1;
        $intermediate * 2;
    }
}
fn main() -> int32 {
    println("SETUP: ", double_after_setup(24));
    return 0;
}
'@
    Manual = @'
import std::fmt::*;
fn main() -> int32 {
    int32 intermediate = 24 + 1;
    println("SETUP: ", intermediate * 2);
    return 0;
}
'@
    Expected = "SETUP: 50"
}
$workloads['multi-emit'] = @{
    Macro = @'
import std::fmt::*;
macro _emit_pair_ &pair [first: int32] [second: int32] -> {
    return in {
        println("PAIR: ", first);
        println("PAIR: ", second);
    }
}
fn main() -> int32 {
    pair 2 3;
    return 0;
}
'@
    Manual = @'
import std::fmt::*;
fn main() -> int32 {
    println("PAIR: ", 2);
    println("PAIR: ", 3);
    return 0;
}
'@
    Expected = "PAIR: 2`nPAIR: 3"
}

$workloadOrder = @('value-tail', 'setup-value-tail', 'multi-emit')
$rows = [System.Collections.Generic.List[object]]::new()
$runtimeOutputs = @{}
foreach ($workloadName in $workloadOrder) {
    foreach ($style in @('Macro', 'Manual')) {
        $sourcePath = Join-Path $outputRoot "$workloadName-$($style.ToLowerInvariant()).lc"
        [System.IO.File]::WriteAllText($sourcePath, $workloads[$workloadName][$style])
        foreach ($backend in @('c99', 'cpp')) {
            $executablePath = Join-Path $outputRoot "$workloadName-$($style.ToLowerInvariant())-$backend.exe"
            $buildArguments = @('build', $sourcePath, '-b', $backend, '-o', $executablePath, '--timings')
            $coldOutput = Invoke-CapturedProcess $compiler $buildArguments
            if ($coldOutput.ExitCode -ne 0) {
                throw "Cold build failed for $workloadName/$style/$backend`n$($coldOutput.Stdout)`n$($coldOutput.Stderr)"
            }
            $coldMs = Get-PipelineMilliseconds ($coldOutput.Stdout + "`n" + $coldOutput.Stderr)
            $warmOutput = Invoke-CapturedProcess $compiler $buildArguments
            if ($warmOutput.ExitCode -ne 0) {
                throw "Warm build failed for $workloadName/$style/$backend`n$($warmOutput.Stdout)`n$($warmOutput.Stderr)"
            }
            $warmMs = Get-PipelineMilliseconds ($warmOutput.Stdout + "`n" + $warmOutput.Stderr)

            $generatedPath = [System.IO.Path]::ChangeExtension($executablePath, $(if ($backend -eq 'c99') { 'c' } else { 'cpp' }))
            if (-not (Test-Path $generatedPath)) { throw "Generated source not found: $generatedPath" }
            $generatedText = [System.IO.File]::ReadAllText($generatedPath)
            $generatedBytes = [System.IO.File]::ReadAllBytes($generatedPath).Length
            $generatedLines = [regex]::Split($generatedText, "`r`n|`n|`r").Length

            $runtime = Invoke-CapturedProcess $executablePath @()
            if ($runtime.ExitCode -ne 0) { throw "Runtime failed for $workloadName/$style/$backend`n$($runtime.Stdout)`n$($runtime.Stderr)" }
            $runtimeText = ($runtime.Stdout -replace '\r\n?', "`n").TrimEnd("`n")
            $runtimeOutputs["$workloadName/$backend/$style"] = $runtimeText
            $rows.Add([pscustomobject]@{
                Workload = $workloadName
                Style = $style.ToLowerInvariant()
                Backend = $backend
                ColdMs = [math]::Round($coldMs, 3)
                WarmMs = [math]::Round($warmMs, 3)
                GeneratedLines = $generatedLines
                GeneratedBytes = $generatedBytes
                Runtime = ($runtimeText -replace '\r?\n', ' | ')
            })
        }
    }
    foreach ($backend in @('c99', 'cpp')) {
        $macroOutput = $runtimeOutputs["$workloadName/$backend/Macro"]
        $manualOutput = $runtimeOutputs["$workloadName/$backend/Manual"]
        if ($macroOutput -ne $manualOutput) {
            throw "Runtime output differs for $workloadName/$backend`nMacro: $macroOutput`nManual: $manualOutput"
        }
        if ($macroOutput -ne $workloads[$workloadName].Expected) {
            throw "Unexpected runtime output for ${workloadName}/${backend}: $macroOutput"
        }
    }
}

Write-Host 'Macro expansion / generated-code benchmark (first invocation then immediate warm repeat; OS caches are not purged)' -ForegroundColor Cyan
$rows | Format-Table Workload, Style, Backend, ColdMs, WarmMs, GeneratedLines, GeneratedBytes, Runtime -AutoSize | Out-String -Width 240 | Write-Host
Write-Host 'Runtime sanity: macro/manual stdout matched exactly for all workloads and both backends.'