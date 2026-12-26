#requires -Version 5.1
<#
Lama installer for Windows.

Remote install (PowerShell):
  irm https://raw.githubusercontent.com/lamalang/lamalang/master/installer/scripts/install.ps1 | iex

Local use:
  powershell -ExecutionPolicy Bypass -File installer\scripts\install.ps1 [-From .\lama-<ver>-windows-x64.zip]
      [-Version <tag>] [-Channel stable|prerelease|auto] [-InstallDir <dir>] [-Sha256 <hex>]
      [-Uninstall] [-NoPath]

Environment fallbacks: LAMA_FROM, LAMA_VERSION, LAMA_CHANNEL, LAMA_INSTALL_DIR, LAMA_SHA256.
#>
[CmdletBinding()]
param(
    [string]$From,
    [string]$Version,
    [string]$Channel,
    [string]$InstallDir,
    [string]$Sha256,
    [switch]$Uninstall,
    [switch]$NoPath
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Repo = 'lamalang/lamalang'
$ApiUrl = "https://api.github.com/repos/$Repo/releases?per_page=100"

if (-not $From -and $env:LAMA_FROM) { $From = $env:LAMA_FROM }
if (-not $Version -and $env:LAMA_VERSION) { $Version = $env:LAMA_VERSION }
if (-not $Channel) {
    if ($env:LAMA_CHANNEL) { $Channel = $env:LAMA_CHANNEL } else { $Channel = 'auto' }
}
if (-not $InstallDir) {
    if ($env:LAMA_INSTALL_DIR) { $InstallDir = $env:LAMA_INSTALL_DIR }
    else { $InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\Lama' }
}
if (-not $Sha256 -and $env:LAMA_SHA256) { $Sha256 = $env:LAMA_SHA256 }

$Channel = $Channel.ToLowerInvariant()
if (@('auto', 'stable', 'prerelease') -notcontains $Channel) {
    throw "Unknown channel '$Channel'. Use stable, prerelease, or auto."
}
$InstallDir = [IO.Path]::GetFullPath($InstallDir).TrimEnd('\')
if ($InstallDir -match '^[A-Za-z]:$') { throw "Refusing to use a drive root as the install directory: $InstallDir" }

function Write-Say([string]$Message) { Write-Host $Message }

function ConvertTo-LamaSemVer([string]$Text) {
    $value = $Text.Trim()
    $value = $value -replace '^[vV]', ''
    $value = $value -replace '\+.*$', ''
    $pre = ''
    $dash = $value.IndexOf('-')
    if ($dash -ge 0) {
        $pre = $value.Substring($dash + 1)
        $value = $value.Substring(0, $dash)
    }
    $parts = $value.Split('.')
    if ($parts.Length -ne 3) { return $null }
    $numbers = @()
    foreach ($part in $parts) {
        $number = [long]0
        if ($part -notmatch '^[0-9]+$' -or -not [long]::TryParse($part, [ref]$number)) { return $null }
        $numbers += $number
    }
    $text = ($parts -join '.')
    if ($pre) { $text = "$text-$pre" }
    return [pscustomobject]@{
        Major = $numbers[0]; Minor = $numbers[1]; Patch = $numbers[2]; Pre = $pre; Text = $text
    }
}

function Compare-LamaPrerelease([string]$Left, [string]$Right) {
    if (-not $Left -and -not $Right) { return 0 }
    if (-not $Left) { return 1 }
    if (-not $Right) { return -1 }
    $a = $Left.Split('.')
    $b = $Right.Split('.')
    $count = [Math]::Min($a.Length, $b.Length)
    for ($i = 0; $i -lt $count; $i++) {
        $x = $a[$i]; $y = $b[$i]
        $xn = $x -match '^[0-9]+$'
        $yn = $y -match '^[0-9]+$'
        if ($xn -and $yn) {
            $order = [Math]::Sign([long]$x - [long]$y)
            if ($order -ne 0) { return $order }
        }
        elseif ($xn) { return -1 }
        elseif ($yn) { return 1 }
        else {
            $order = [string]::CompareOrdinal($x, $y)
            if ($order -ne 0) { return [Math]::Sign($order) }
        }
    }
    return [Math]::Sign($a.Length - $b.Length)
}

function Compare-LamaSemVer($Left, $Right) {
    if ($Left.Major -ne $Right.Major) { return [Math]::Sign($Left.Major - $Right.Major) }
    if ($Left.Minor -ne $Right.Minor) { return [Math]::Sign($Left.Minor - $Right.Minor) }
    if ($Left.Patch -ne $Right.Patch) { return [Math]::Sign($Left.Patch - $Right.Patch) }
    return Compare-LamaPrerelease $Left.Pre $Right.Pre
}

function Get-LamaSha256([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-SumsHash([string]$SumsPath, [string]$FileName) {
    if (-not (Test-Path -LiteralPath $SumsPath -PathType Leaf)) { return $null }
    foreach ($line in (Get-Content -LiteralPath $SumsPath)) {
        if ($line -match '^\s*([0-9A-Fa-f]{64})\s+\*?(\S+)\s*$') {
            $name = $Matches[2]
            $name = $name.Substring($name.LastIndexOf('/') + 1)
            if ($name -ieq $FileName) { return $Matches[1].ToLowerInvariant() }
        }
    }
    return $null
}

function Send-LamaEnvironmentChange {
    try {
        if (-not ('LamaInstaller.NativeMethods' -as [type])) {
            Add-Type -Namespace 'LamaInstaller' -Name 'NativeMethods' -MemberDefinition @'
[DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, UIntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out UIntPtr lpdwResult);
'@
        }
        $result = [UIntPtr]::Zero
        [void][LamaInstaller.NativeMethods]::SendMessageTimeout(
            [IntPtr]0xffff, 0x001A, [UIntPtr]::Zero, 'Environment', 0x0002, 5000, [ref]$result)
    }
    catch { }
}

function Remove-LamaPathEntry([string]$Scope, [string]$BinDir) {
    $existing = [Environment]::GetEnvironmentVariable('Path', $Scope)
    if (-not $existing) { return }
    $kept = @()
    $changed = $false
    foreach ($entry in $existing.Split(';')) {
        $clean = $entry.Trim().Trim('"').TrimEnd('\')
        if ($clean -and ($clean -ine $BinDir)) { $kept += $entry }
        elseif ($clean) { $changed = $true }
    }
    if ($changed) {
        [Environment]::SetEnvironmentVariable('Path', ($kept -join ';'), $Scope)
    }
}

function Remove-LamaAssociations([string]$BinDir) {
    $classes = 'HKCU:\Software\Classes'
    $exe = (Join-Path $BinDir 'lama.exe').ToLowerInvariant()
    $progId = Join-Path $classes 'Lama.Source'
    $commandKey = Join-Path $progId 'shell\open\command'
    $owned = $false
    if (Test-Path -LiteralPath $commandKey) {
        $command = (Get-Item -LiteralPath $commandKey).GetValue('')
        if ($command -and $command.ToLowerInvariant().Contains($exe)) { $owned = $true }
    }
    if (-not $owned) { return }
    foreach ($ext in @('.lc', '.llama')) {
        $key = Join-Path $classes $ext
        if (-not (Test-Path -LiteralPath $key)) { continue }
        $value = (Get-Item -LiteralPath $key).GetValue('')
        if ($value -eq 'Lama.Source') {
            Remove-Item -LiteralPath $key -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
    Remove-Item -LiteralPath $progId -Recurse -Force -ErrorAction SilentlyContinue
}

if ($Uninstall) {
    $binDir = Join-Path $InstallDir 'bin'
    Remove-LamaPathEntry 'User' $binDir
    try { Remove-LamaPathEntry 'Machine' $binDir } catch { }
    try { Remove-LamaAssociations $binDir } catch { }
    if (Test-Path -LiteralPath $InstallDir) {
        foreach ($item in @('bin', 'std')) {
            $path = Join-Path $InstallDir $item
            if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Recurse -Force }
        }
        foreach ($file in @('LICENSE', 'README.md', 'VERSION')) {
            $path = Join-Path $InstallDir $file
            if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Force }
        }
        Get-ChildItem -LiteralPath $InstallDir -Filter '.lama-backup-*' -Force -ErrorAction SilentlyContinue |
            Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
    }
    Send-LamaEnvironmentChange
    if ((Test-Path -LiteralPath $InstallDir) -and -not (Get-ChildItem -LiteralPath $InstallDir -Force)) {
        Remove-Item -LiteralPath $InstallDir -Force
    }
    Write-Say "Removed Lama from $InstallDir."
    exit 0
}

$rawArch = $env:PROCESSOR_ARCHITEW6432
if (-not $rawArch) { $rawArch = $env:PROCESSOR_ARCHITECTURE }
switch ("$rawArch".ToUpperInvariant()) {
    'AMD64' { $arch = 'x64' }
    'ARM64' { $arch = 'arm64' }
    'X86' { $arch = 'x86' }
    default { throw "No prebuilt release archive is published for Windows architecture '$rawArch'." }
}

$work = Join-Path ([IO.Path]::GetTempPath()) ('lama-install-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work -Force | Out-Null
try {
    $archive = $null
    $expected = $null
    $requested = $null
    if ($Version) { $requested = ($Version -replace '^[vV]', '') }

    if ($From) {
        $archive = [IO.Path]::GetFullPath($From)
        if (-not (Test-Path -LiteralPath $archive -PathType Leaf)) { throw "Archive not found: $archive" }
        $fileName = [IO.Path]::GetFileName($archive)
        if ($Sha256) {
            $expected = $Sha256.Trim().ToLowerInvariant()
        }
        else {
            $sumsPath = Join-Path ([IO.Path]::GetDirectoryName($archive)) 'SHA256SUMS.txt'
            $expected = Get-SumsHash $sumsPath $fileName
            if (-not $expected) {
                throw "No -Sha256 was given and '$fileName' was not found in $sumsPath."
            }
        }
    }
    else {
        Write-Say 'Finding the latest Lama release...'
        $headers = @{ 'User-Agent' = 'lama-installer'; 'Accept' = 'application/vnd.github+json' }
        $releases = @(Invoke-RestMethod -Uri $ApiUrl -Headers $headers -UseBasicParsing)
        $candidates = @()
        foreach ($release in $releases) {
            if ($release.draft) { continue }
            $parsed = ConvertTo-LamaSemVer ([string]$release.tag_name)
            if (-not $parsed) { continue }
            $isPre = [bool]$release.prerelease -or ($parsed.Pre -ne '')
            $candidates += [pscustomobject]@{
                Release = $release; Version = $parsed; Prerelease = $isPre
            }
        }
        $chosen = $null
        if ($requested) {
            $wanted = ConvertTo-LamaSemVer $requested
            if (-not $wanted) { throw "Invalid version: $requested" }
            foreach ($candidate in $candidates) {
                if ((Compare-LamaSemVer $candidate.Version $wanted) -eq 0) { $chosen = $candidate; break }
            }
            if (-not $chosen) { throw "Release '$Version' was not found in $Repo." }
        }
        else {
            $stable = @($candidates | Where-Object { -not $_.Prerelease })
            $pre = @($candidates | Where-Object { $_.Prerelease })
            if ($Channel -eq 'stable') { $pool = $stable }
            elseif ($Channel -eq 'prerelease') { $pool = $pre }
            elseif ($stable.Count -gt 0) { $pool = $stable }
            else { $pool = $pre }
            if ($pool.Count -eq 0) { throw "No $Channel release was found in $Repo." }
            foreach ($candidate in $pool) {
                if ((-not $chosen) -or ((Compare-LamaSemVer $candidate.Version $chosen.Version) -gt 0)) {
                    $chosen = $candidate
                }
            }
        }
        $versionText = $chosen.Version.Text
        $assetName = "lama-$versionText-windows-$arch.zip"
        $asset = $chosen.Release.assets | Where-Object { $_.name -eq $assetName } | Select-Object -First 1
        if (-not $asset) {
            throw "Release $($chosen.Release.tag_name) does not include the expected asset '$assetName'."
        }
        $sumsAsset = $chosen.Release.assets | Where-Object { $_.name -eq 'SHA256SUMS.txt' } | Select-Object -First 1
        if (-not $sumsAsset) {
            throw "Release $($chosen.Release.tag_name) does not include SHA256SUMS.txt."
        }
        $downloadHeaders = @{ 'User-Agent' = 'lama-installer' }
        Write-Say "Downloading Lama $versionText..."
        $archive = Join-Path $work $assetName
        Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $archive -Headers $downloadHeaders -UseBasicParsing
        $sumsPath = Join-Path $work 'SHA256SUMS.txt'
        Invoke-WebRequest -Uri $sumsAsset.browser_download_url -OutFile $sumsPath -Headers $downloadHeaders -UseBasicParsing
        $expected = Get-SumsHash $sumsPath $assetName
        if (-not $expected) { throw "'$assetName' is not listed in the release SHA256SUMS.txt." }
        if (-not $requested) { $requested = $versionText }
    }

    $actual = Get-LamaSha256 $archive
    if ($actual -ne $expected) {
        throw "SHA-256 mismatch for $archive. Expected $expected, got $actual."
    }
    Write-Say 'SHA-256 verified.'

    $extract = Join-Path $work 'extract'
    New-Item -ItemType Directory -Path $extract -Force | Out-Null
    Expand-Archive -LiteralPath $archive -DestinationPath $extract -Force
    $payload = $null
    if ((Test-Path -LiteralPath (Join-Path $extract 'bin\lama.exe')) -or
        (Test-Path -LiteralPath (Join-Path $extract 'bin\lama'))) {
        $payload = $extract
    }
    else {
        $matches = @()
        foreach ($dir in @(Get-ChildItem -LiteralPath $extract -Directory)) {
            if ((Test-Path -LiteralPath (Join-Path $dir.FullName 'bin\lama.exe')) -or
                (Test-Path -LiteralPath (Join-Path $dir.FullName 'bin\lama'))) {
                $matches += $dir.FullName
            }
        }
        if ($matches.Count -eq 1) { $payload = $matches[0] }
        elseif ($matches.Count -eq 0) { throw 'The archive does not contain bin\lama.exe.' }
        else { throw 'The archive contains more than one top-level application folder.' }
    }

    $versionFile = Join-Path $payload 'VERSION'
    if (-not (Test-Path -LiteralPath $versionFile -PathType Leaf)) {
        throw 'The archive is missing the VERSION marker.'
    }
    $stagedText = (Get-Content -LiteralPath $versionFile -TotalCount 1).Trim()
    $staged = ConvertTo-LamaSemVer $stagedText
    if (-not $staged) { throw "The archive VERSION is invalid: $stagedText" }
    if ($requested) {
        $wanted = ConvertTo-LamaSemVer $requested
        if ((Compare-LamaSemVer $staged $wanted) -ne 0) {
            throw "The archive contains Lama $($staged.Text), but $($wanted.Text) was requested."
        }
    }

    $managed = @('bin', 'std', 'LICENSE', 'README.md', 'VERSION')
    $backup = Join-Path $InstallDir ('.lama-backup-' + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    New-Item -ItemType Directory -Path $backup -Force | Out-Null
    try {
        foreach ($item in $managed) {
            $existing = Join-Path $InstallDir $item
            if (Test-Path -LiteralPath $existing) {
                Move-Item -LiteralPath $existing -Destination (Join-Path $backup $item) -Force
            }
        }
        Copy-Item -LiteralPath (Join-Path $payload 'bin') -Destination (Join-Path $InstallDir 'bin') -Recurse -Force
        Copy-Item -LiteralPath (Join-Path $payload 'std') -Destination (Join-Path $InstallDir 'std') -Recurse -Force
        foreach ($file in @('LICENSE', 'README.md', 'VERSION')) {
            $source = Join-Path $payload $file
            if (Test-Path -LiteralPath $source -PathType Leaf) {
                Copy-Item -LiteralPath $source -Destination (Join-Path $InstallDir $file) -Force
            }
        }
    }
    catch {
        $failure = $_
        foreach ($item in $managed) {
            $target = Join-Path $InstallDir $item
            if (Test-Path -LiteralPath $target) {
                Remove-Item -LiteralPath $target -Recurse -Force -ErrorAction SilentlyContinue
            }
            $saved = Join-Path $backup $item
            if (Test-Path -LiteralPath $saved) {
                Move-Item -LiteralPath $saved -Destination $target -Force -ErrorAction SilentlyContinue
            }
        }
        Remove-Item -LiteralPath $backup -Recurse -Force -ErrorAction SilentlyContinue
        throw "Install failed; previous files were restored. $($failure.Exception.Message)"
    }
    Remove-Item -LiteralPath $backup -Recurse -Force -ErrorAction SilentlyContinue

    $binDir = Join-Path $InstallDir 'bin'
    if (-not $NoPath) {
        $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
        $present = $false
        if ($userPath) {
            foreach ($entry in $userPath.Split(';')) {
                if ($entry.Trim().Trim('"').TrimEnd('\') -ieq $binDir) { $present = $true }
            }
        }
        if (-not $present) {
            if ($userPath) { $newPath = $binDir + ';' + $userPath } else { $newPath = $binDir }
            [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
            Send-LamaEnvironmentChange
            Write-Say "Added $binDir to the user PATH. Open a new terminal to use 'lama'."
        }
    }

    $lamaExe = Join-Path $binDir 'lama.exe'
    try {
        $versionOutput = & $lamaExe --version 2>&1
        if ($LASTEXITCODE -ne 0) { Write-Warning "lama --version returned exit code $LASTEXITCODE." }
        else { Write-Say "Installed: $versionOutput" }
    }
    catch { Write-Warning "Could not run $lamaExe --version." }

    $compiler = $null
    foreach ($name in @('cl.exe', 'g++.exe', 'gcc.exe', 'clang++.exe', 'clang.exe')) {
        $found = Get-Command $name -ErrorAction SilentlyContinue
        if ($found) { $compiler = $found.Source; break }
    }
    if (-not $compiler) {
        Write-Warning 'No C/C++ compiler (cl, g++, gcc, clang++, clang) was found on PATH.'
        Write-Host 'Lama compiles programs with a C/C++ toolchain. Install Visual Studio Build Tools (Desktop development with C++) or MSYS2/MinGW-w64, then open a new terminal.'
    }
    else { Write-Say "Compiler found: $compiler" }

    Write-Say "Lama $($staged.Text) installed to $InstallDir."
}
finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
