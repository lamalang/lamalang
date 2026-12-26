#requires -Version 5.1
<#
Builds the Windows release assets for Lama:

  x64:   lama-<version>-windows-x64.zip
         lama-<version>-windows-x64-portable.zip   (root layout, optional tcc/ sidecar)
         lama-<version>-windows-x64-setup.exe      (unless -SkipInstaller)
  x86:   lama-<version>-windows-x86.zip
         lama-<version>-windows-x86-setup.exe      (unless -SkipInstaller)
  arm64: lama-<version>-windows-arm64.zip           (archive only)

Usage (from the repository root):
  powershell -ExecutionPolicy Bypass -File installer\scripts\build_windows.ps1
  powershell -ExecutionPolicy Bypass -File installer\scripts\build_windows.ps1 -Arch x86 -Version 0.1.6-s4nsnf -SkipBuild
  powershell -ExecutionPolicy Bypass -File installer\scripts\build_windows.ps1 -IncludeTcc -TccDir C:\tcc

The portable archive layout is:

  lama.exe                 (root, next to std/)
  std/
  tcc/                     (only with -IncludeTcc or -TccDir; C99 only)
  LICENSE
  README.md
  VERSION
  README-PORTABLE.txt

TCC is Tiny C Compiler. It is LGPL-2.1 software and is added as a sidecar
folder. It is never embedded in lama.exe and is never used for C++ builds.
#>
[CmdletBinding()]
param(
    [string]$Version,
    [ValidateSet('x64', 'x86', 'arm64')]
    [string]$Arch = 'x64',
    [switch]$SkipBuild,
    [switch]$SkipInstaller,
    [switch]$IncludeTcc,
    [string]$TccDir
)

$ErrorActionPreference = 'Stop'
$repoRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))
Set-Location -LiteralPath $repoRoot

if (-not $Version) {
    foreach ($line in (Get-Content -LiteralPath (Join-Path $repoRoot 'Cargo.toml'))) {
        if ($line -match '^\s*version\s*=\s*"([^"]+)"') {
            $Version = $Matches[1]
            break
        }
    }
}
if (-not $Version) { throw 'Could not read the version from Cargo.toml. Pass -Version.' }
if ($Version -notmatch '^[0-9A-Za-z][0-9A-Za-z.+~-]*$') { throw "Invalid version: $Version" }

# Inno Setup needs a four-part numeric version (for example 0.1.6.0).
$NumericVersion = '0.0.0.0'
if ($Version -match '^(\d+)\.(\d+)\.(\d+)') {
    $NumericVersion = "$($Matches[1]).$($Matches[2]).$($Matches[3]).0"
}

$targetMap = @{
    x64   = 'x86_64-pc-windows-msvc'
    x86   = 'i686-pc-windows-msvc'
    arm64 = 'aarch64-pc-windows-msvc'
}
$rustTarget = $targetMap[$Arch]
if ($Arch -eq 'x64') {
    $compiler = Join-Path $repoRoot 'target\release\lama.exe'
} else {
    $compiler = Join-Path $repoRoot ("target\$rustTarget\release\lama.exe")
}

function Copy-FilteredTree([string]$Source, [string]$Destination) {
    New-Item -ItemType Directory -Path $Destination -Force | Out-Null
    foreach ($item in Get-ChildItem -LiteralPath $Source -Force) {
        if ($item.PSIsContainer) {
            if ($item.Name -eq '__pycache__') { continue }
            Copy-FilteredTree $item.FullName (Join-Path $Destination $item.Name)
        }
        else {
            if (@('.o', '.obj', '.pyc') -contains $item.Extension.ToLowerInvariant()) { continue }
            Copy-Item -LiteralPath $item.FullName -Destination (Join-Path $Destination $item.Name) -Force
        }
    }
}

$dist = Join-Path $repoRoot 'installer\dist'
New-Item -ItemType Directory -Path $dist -Force | Out-Null

$sqliteSource = Join-Path $repoRoot 'src\std\clib\sqlite3.c'
if (-not $SkipBuild) {
    if (-not (Test-Path -LiteralPath $sqliteSource)) {
        $python = Get-Command python -ErrorAction SilentlyContinue
        if (-not $python) { throw 'Python is required to fetch the SQLite source. Install Python or run installer\scripts\fetch_sqlite.py manually.' }
        & $python.Source (Join-Path $repoRoot 'installer\scripts\fetch_sqlite.py')
        if ($LASTEXITCODE -ne 0) { throw 'fetch_sqlite.py failed.' }
    }
    if ($Arch -eq 'x64') {
        cargo build --release
    } else {
        rustup target add $rustTarget
        if ($LASTEXITCODE -ne 0) { throw "rustup target add $rustTarget failed." }
        cargo build --release --target $rustTarget
    }
    if ($LASTEXITCODE -ne 0) { throw 'cargo build --release failed.' }
}

if (-not (Test-Path -LiteralPath $compiler -PathType Leaf)) {
    throw "Missing compiler: $compiler. Build the $Arch target first."
}
foreach ($required in @('LICENSE', 'README.md', 'src\std')) {
    if (-not (Test-Path -LiteralPath (Join-Path $repoRoot $required))) {
        throw "Missing release input: $required"
    }
}

$stage = Join-Path ([IO.Path]::GetTempPath()) ('lama-stage-' + [Guid]::NewGuid().ToString('N'))
try {
    # Standard payload: bin/lama.exe, std/, LICENSE, README.md, VERSION.
    New-Item -ItemType Directory -Path (Join-Path $stage 'bin') -Force | Out-Null
    Copy-Item -LiteralPath $compiler -Destination (Join-Path $stage 'bin\lama.exe') -Force
    Copy-FilteredTree (Join-Path $repoRoot 'src\std') (Join-Path $stage 'std')
    Copy-Item -LiteralPath (Join-Path $repoRoot 'LICENSE') -Destination (Join-Path $stage 'LICENSE') -Force
    Copy-Item -LiteralPath (Join-Path $repoRoot 'README.md') -Destination (Join-Path $stage 'README.md') -Force
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [IO.File]::WriteAllText((Join-Path $stage 'VERSION'), "$Version`n", $utf8NoBom)

    $zip = Join-Path $dist "lama-$Version-windows-$Arch.zip"
    if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip -Force
    if (-not (Test-Path -LiteralPath $zip -PathType Leaf)) { throw "Archive was not created: $zip" }
}
finally {
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
}

$portableZip = $null
if ($Arch -eq 'x64') {
    $portableStage = Join-Path ([IO.Path]::GetTempPath()) ('lama-portable-' + [Guid]::NewGuid().ToString('N'))
    try {
        New-Item -ItemType Directory -Path $portableStage -Force | Out-Null
        Copy-Item -LiteralPath $compiler -Destination (Join-Path $portableStage 'lama.exe') -Force
        Copy-FilteredTree (Join-Path $repoRoot 'src\std') (Join-Path $portableStage 'std')
        Copy-Item -LiteralPath (Join-Path $repoRoot 'LICENSE') -Destination (Join-Path $portableStage 'LICENSE') -Force
        Copy-Item -LiteralPath (Join-Path $repoRoot 'README.md') -Destination (Join-Path $portableStage 'README.md') -Force
        $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
        [IO.File]::WriteAllText((Join-Path $portableStage 'VERSION'), "$Version`n", $utf8NoBom)

        $tccIncluded = $false
        if ($IncludeTcc -or $TccDir) {
            if (-not $TccDir) {
                throw '-IncludeTcc needs -TccDir <path> that contains tcc.exe, include/, lib/, and COPYING.'
            }
            $tccSource = [IO.Path]::GetFullPath($TccDir)
            if (Test-Path -LiteralPath (Join-Path $tccSource 'tcc\tcc.exe') -PathType Leaf) {
                $tccSource = Join-Path $tccSource 'tcc'
            }
            if (-not (Test-Path -LiteralPath (Join-Path $tccSource 'tcc.exe') -PathType Leaf)) {
                throw "TCC sidecar not found: $tccSource\tcc.exe. Provide the unpacked TCC win64 package."
            }
            $licenseFile = $null
            foreach ($name in @('COPYING', 'LICENSE', 'COPYING.txt', 'LICENSE.txt')) {
                if (Test-Path -LiteralPath (Join-Path $tccSource $name) -PathType Leaf) {
                    $licenseFile = Join-Path $tccSource $name
                    break
                }
            }
            if (-not $licenseFile) {
                throw "TCC license file (COPYING) is missing in $tccSource. Tiny C Compiler is LGPL-2.1; include its license text."
            }
            Copy-FilteredTree $tccSource (Join-Path $portableStage 'tcc')
            if ($licenseFile) {
                Copy-Item -LiteralPath $licenseFile -Destination (Join-Path $portableStage 'tcc\COPYING') -Force
            }
            $tccIncluded = $true
        }

        $portableReadme = @'
Lama portable bundle (Windows x64)
==================================

Copy this folder to a USB drive or any other location, then run:

  lama.exe --version
  lama.exe hello.lc -b interpreter
  lama.exe hello.lc -b c99

The compiler contains the standard library, so a lone lama.exe also runs
interpreter programs with no std/ folder next to it. This bundle also keeps
std/ on disk for editors and tools that expect it.

C99 compilation:
  If tcc/ is present, lama uses tcc/tcc.exe for the C99 backend when gcc
  and clang are not on PATH. Tiny C Compiler targets C99 only; it is not
  used for the C++ backend. The official TCC win64 package has no
  winsock2.h, so programs that need the Windows socket headers may still
  need gcc or clang.

Updating:
  This portable folder is not an installed layout, so lama update does not
  change it. Download a new release archive and replace the folder instead.
'@
        [IO.File]::WriteAllText((Join-Path $portableStage 'README-PORTABLE.txt'), $portableReadme + "`n", $utf8NoBom)

        $portableZip = Join-Path $dist "lama-$Version-windows-x64-portable.zip"
        if (Test-Path -LiteralPath $portableZip) { Remove-Item -LiteralPath $portableZip -Force }
        Compress-Archive -Path (Join-Path $portableStage '*') -DestinationPath $portableZip -Force
        if (-not (Test-Path -LiteralPath $portableZip -PathType Leaf)) { throw "Portable archive was not created: $portableZip" }
        if (-not $tccIncluded) {
            Write-Host 'Portable archive has no tcc/ sidecar (use -IncludeTcc -TccDir <path> to add it).'
        }
    }
    finally {
        Remove-Item -LiteralPath $portableStage -Recurse -Force -ErrorAction SilentlyContinue
    }
}

$setup = Join-Path $dist "lama-$Version-windows-$Arch-setup.exe"
if (-not $SkipInstaller) {
    if ($Arch -eq 'arm64') {
        throw 'Inno Setup builds x64 and x86 installers only. Use -SkipInstaller for arm64.'
    }
    $candidates = @()
    if ($env:ISCC_PATH) { $candidates += $env:ISCC_PATH }
    if (${env:ProgramFiles(x86)}) { $candidates += (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe') }
    if ($env:ProgramFiles) { $candidates += (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe') }
    $iscc = $null
    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path -LiteralPath $candidate -PathType Leaf)) { $iscc = $candidate; break }
    }
    if (-not $iscc) {
        $command = Get-Command iscc.exe -ErrorAction SilentlyContinue
        if ($command) { $iscc = $command.Source }
    }
    if (-not $iscc) {
        throw 'Inno Setup 6 (ISCC.exe) was not found. Install Inno Setup 6, set ISCC_PATH, or pass -SkipInstaller.'
    }
    $isccOutput = @()
    $previousErrorAction = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & $iscc "/DAppVersion=$Version" "/DNumericVersion=$NumericVersion" "/DTargetArch=$Arch" "/DSourceExe=$compiler" (Join-Path $repoRoot 'installer\windows\lama.iss') 2>&1 |
            ForEach-Object {
                $line = "$_"
                $isccOutput += $line
                Write-Host $line
            }
        $isccExit = $LASTEXITCODE
    }
    finally {
        $ErrorActionPreference = $previousErrorAction
    }
    if ($isccExit -ne 0) {
        Write-Host '--- Inno Setup (ISCC) output ---'
        $isccOutput | ForEach-Object { Write-Host $_ }
        Write-Host '--- End Inno Setup output ---'
        throw "Inno Setup failed with exit code $isccExit."
    }
    if (-not (Test-Path -LiteralPath $setup -PathType Leaf)) { throw "Expected installer was not created: $setup" }
}

Write-Host "Archive:          $zip"
if ($portableZip) { Write-Host "Portable archive: $portableZip" }
if (-not $SkipInstaller) { Write-Host "Installer:        $setup" }
