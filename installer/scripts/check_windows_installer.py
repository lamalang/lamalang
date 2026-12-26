#!/usr/bin/env python3
"""Static checks for installer/windows/lama.iss and its input files."""
import hashlib
import re
import sys
from pathlib import Path


repo_root = Path(__file__).resolve().parents[2]
script = repo_root / "installer" / "windows" / "lama.iss"
contents = script.read_text(encoding="utf-8")
errors = []


def require(condition: bool, message: str) -> None:
    if not condition:
        errors.append(message)


def section(name: str) -> str:
    match = re.search(
        rf"^\[{re.escape(name)}\]\s*(.*?)(?=^\[|\Z)",
        contents,
        re.IGNORECASE | re.MULTILINE | re.DOTALL,
    )
    return match.group(1) if match else ""


# 1. Dynamic version, never a hardcoded release in the wizard text.
define = re.search(r'#ifndef AppVersion\s+#define AppVersion "([^"]+)"', contents)
require(bool(define), "AppVersion must be guarded by #ifndef with a build-script override.")
if define:
    require(
        define.group(1) == "0.0.0-dev",
        "AppVersion fallback must be '0.0.0-dev' (the build script passes /DAppVersion=).",
    )
require(
    "AppVersion={#AppVersion}" in contents,
    "AppVersion must use the preprocessor define.",
)
numeric_define = re.search(
    r'#ifndef NumericVersion\s+#define NumericVersion "([^"]+)"', contents
)
require(
    bool(numeric_define),
    "NumericVersion must be guarded by #ifndef for VersionInfoVersion.",
)
require(
    "VersionInfoVersion={#NumericVersion}" in contents,
    "VersionInfoVersion must use the numeric VersionInfo define.",
)
require(
    re.search(r'#ifndef TargetArch\s+#define TargetArch "(x64|x86)"', contents)
    is not None,
    "TargetArch must be guarded by #ifndef with an x64/x86 default.",
)
require(
    "lama-{#AppVersion}-windows-{#TargetArch}-setup" in contents,
    "OutputBaseFilename must include the AppVersion and TargetArch defines.",
)
require(
    "{#AppVersion}" in contents.split("[Code]")[-1],
    "Welcome text must show the dynamic version.",
)
require(
    "preliminary installer prototype" not in contents
    and "prepared with AI assistance" not in contents,
    "Remove the old prototype/AI disclaimer from the wizard text.",
)

# 2. License page uses the root MIT LICENSE and the file exists.
license_match = re.search(r"^LicenseFile=(.+)$", contents, re.MULTILINE)
require(bool(license_match), "LicenseFile must be set so the License Agreement page is shown.")
if license_match:
    license_value = license_match.group(1).strip()
    resolved = (script.parent / license_value.replace("\\", "/")).resolve()
    require(resolved.is_file(), f"LicenseFile does not exist: {resolved}")


# 3. Per-user default install, admin optional through the standard dialog.
require(
    "DefaultDirName={autopf}\\Lama" in contents,
    "DefaultDirName must be {autopf}\\Lama (per-user by default).",
)
require(
    "PrivilegesRequired=lowest" in contents,
    "PrivilegesRequired must be lowest so no admin rights are required by default.",
)
require(
    "PrivilegesRequiredOverridesAllowed=dialog" in contents,
    "Machine-wide installs must be optional through PrivilegesRequiredOverridesAllowed=dialog.",
)

# 4. Components for the Node-style selectable setup.
components = section("Components")
for name in ("core", "path", "assoc", "shortcuts", "toolchain"):
    require(
        re.search(rf'^Name: "{name}"', components, re.MULTILINE) is not None,
        f"Missing component '{name}'.",
    )
require('Flags: fixed' in components, "The core component must be fixed/required.")
require(
    re.search(r'^Name: "core".*Types:.*\bcustom\b', components, re.MULTILINE) is not None,
    "Core component should be present in the custom setup type.",
)

# 5. Payload files: compiler, stdlib, license, readme.
files = section("Files")
require('Source: "{#SourceExe}"' in files, "lama.exe is not installed.")
require("#ifndef SourceExe" in contents, "SourceExe must be overridable for each architecture.")
require('DestDir: "{app}\\bin"' in files, "lama.exe must go to {app}\\bin.")
require(
    'if TargetArch == "x86"' in contents and "ArchitecturesInstallIn64BitMode" in contents,
    "Architecture flags must apply only to non-x86 targets.",
)
require('Source: "..\\..\\src\\std\\*"' in files, "The std/ tree is not installed.")
require('DestDir: "{app}\\std"' in files, "The std/ tree must go to {app}\\std.")
require('Source: "..\\..\\LICENSE"' in files, "LICENSE must be installed.")
require('Source: "..\\..\\README.md"' in files, "README.md must be installed.")

# 6. Upgrade cleanup and uninstall.
install_delete = section("InstallDelete")
require('Name: "{app}\\bin"' in install_delete, "bin/ must be cleaned on upgrade.")
require('Name: "{app}\\std"' in install_delete, "std/ must be cleaned on upgrade.")
uninstall_delete = section("UninstallDelete")
require('Name: "{app}\\std"' in uninstall_delete, "std/ must be removed on uninstall.")
require('Name: "{app}\\bin"' in uninstall_delete, "bin/ must be removed on uninstall.")

# 7. File associations (.lc / .llama) per-user safe, under Software\Classes.
registry = section("Registry")
require(
    'Subkey: "Software\\Classes\\.lc"' in registry,
    ".lc association is missing from Software\\Classes.",
)
require(
    'Subkey: "Software\\Classes\\.llama"' in registry,
    ".llama association is missing from Software\\Classes.",
)
require(
    'Subkey: "Software\\Classes\\Lama.Source"' in registry,
    "Lama.Source ProgID is missing from Software\\Classes.",
)
require("Root: HKA;" in registry, "Associations must use HKA for per-user installs.")
require("uninsdeletevalue" in registry, "Associations must be removed on uninstall.")
require(
    'ValueData: """{app}\\bin\\lama.exe"" ""%1"""' in registry,
    "Association open command must call {app}\\bin\\lama.exe.",
)
for line in registry.splitlines():
    stripped = line.strip()
    if not stripped or stripped.startswith(";"):
        continue
    root_match = re.search(r'^Root:\s*([A-Za-z]+)\s*;', stripped)
    subkey_match = re.search(r'Subkey:\s*"([^"]*)"', stripped)
    require(
        root_match is not None and subkey_match is not None,
        f"Unparseable [Registry] line: {stripped}",
    )
    if not root_match or not subkey_match:
        continue
    root = root_match.group(1).upper()
    subkey = subkey_match.group(1)
    lower = subkey.lower()
    is_assoc = lower in (".lc", ".llama") or lower.startswith("lama.source")
    if root in ("HKA", "HKLM", "HKCU") and is_assoc:
        require(
            lower.startswith("software\\classes\\"),
            f"[Registry] must write associations under Software\\Classes, not {root}\\{subkey}.",
        )
    if "uninsdeletekey" in stripped.lower():
        require(
            lower.strip("\\") != "software\\classes",
            "Never put uninsdeletekey on Software\\Classes itself.",
        )

# 8. PATH editing is idempotent and handles both HKCU and HKLM.
code = section("Code")
require("procedure AddLamaToPath" in code, "AddLamaToPath procedure is missing.")
require("procedure RemoveLamaFromPath" in code, "RemoveLamaFromPath procedure is missing.")
require("PathContainsEntry" in code, "PATH duplicates are not checked.")
require("IsAdminInstallMode" in code, "PATH editing must handle machine-wide installs.")
require(
    re.search(r"CurUninstallStepChanged.*RemoveLamaFromPath", code, re.DOTALL) is not None,
    "Uninstall must remove the PATH entry.",
)
require(
    "WizardIsComponentSelected('path')" in code,
    "The PATH component must gate AddLamaToPath.",
)

# 9. Post-install checks and optional actions.
run = section("Run")
require(
    "lama.exe\"\" --version" in run or "lama.exe\" --version" in run,
    "The finish page must offer the lama --version verification prompt.",
)
require("lamalang.github.io/lamalang/" in run, "The finish page must offer the docs site.")
require("postinstall" in run, "Finish-page actions must be postinstall entries.")
require("procedure CheckToolchain" in code, "Toolchain check procedure is missing.")
require("cl.exe" in code and "gcc.exe" in code and "clang++.exe" in code,
        "Toolchain check must detect cl, gcc, and clang.")

# 10. Config initialization keeps the existing safe USERPROFILE logic.
config_setup = re.search(r"procedure InitializeUserConfig\b(.*?)\nend;", code, re.DOTALL)
require(bool(config_setup), "InitializeUserConfig procedure was not found.")
if config_setup:
    body = config_setup.group(1)
    require("GetEnv('USERPROFILE')" in body,
            "InitializeUserConfig must resolve USERPROFILE from the environment.")
    require(
        len(re.findall(r"if FileExists\(ConfigPath\) then\s+Exit;", body)) >= 2,
        "Existing config files must remain untouched before and after directory creation.",
    )
    require(
        re.search(r"SaveStringToFile\(ConfigPath,\s*ConfigContents,\s*False\)", body)
        is not None,
        "Config initialization must write only after checking for an existing file.",
    )
require("{userprofile}" not in contents.lower(), "Do not use Inno's {userprofile} constant.")

# 11. Branding assets exist.
for asset in ("lama.ico", "wizard-sidebar.bmp", "wizard-header.bmp"):
    asset_path = script.parent / "assets" / asset
    require(asset_path.is_file(), f"Missing branding asset: {asset_path}")

# 12. Vendored TCC LGPL-2.1 text matches the pinned canonical SHA-256, and the
# Pascal script does not redeclare Inno Setup built-in constants.
lgpl_path = script.parent / "tcc-license" / "COPYING.LGPL-2.1"
lgpl_sha = "20e50fe7aae3e56378ebf0417d9de904f55a0e61e4df315333e632a4d3555d95"
require(lgpl_path.is_file(), f"Missing vendored LGPL-2.1 text: {lgpl_path}")
if lgpl_path.is_file():
    actual_sha = hashlib.sha256(lgpl_path.read_bytes()).hexdigest()
    require(
        actual_sha == lgpl_sha,
        f"Vendored LGPL-2.1 text SHA-256 mismatch: {actual_sha}",
    )
require(
    re.search(r"^\s*HWND_BROADCAST\s*=", code, re.MULTILINE) is None,
    "Do not redeclare HWND_BROADCAST in [Code]; Inno Setup defines it.",
)

if errors:
    for error in errors:
        print(f"ERROR: {error}", file=sys.stderr)
    raise SystemExit(1)

print("Windows installer checks passed.")
