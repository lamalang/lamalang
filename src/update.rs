//! `lama update`: self-update from GitHub Releases.
//!
//! The installed layout is the same one used by the release archives:
//!
//! ```text
//! <root>/bin/lama(.exe)
//! <root>/std/...
//! <root>/LICENSE
//! <root>/README.md
//! <root>/VERSION
//! ```

use std::cmp::Ordering;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const REPO: &str = "lamalang/lamalang";
const RELEASES_URL: &str = "https://api.github.com/repos/lamalang/lamalang/releases?per_page=100";
const INSTALLED_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq, Eq)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Vec<String>,
}

impl SemVer {
    fn parse(value: &str) -> Result<Self, String> {
        let trimmed = value.trim().trim_start_matches('v');
        let without_build = trimmed.split('+').next().unwrap_or(trimmed);
        let (core, pre_text) = match without_build.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (without_build, None),
        };
        let mut parts = core.split('.');
        let mut next = |name: &str| -> Result<u64, String> {
            let part = parts
                .next()
                .ok_or_else(|| format!("Invalid version '{value}': missing {name} number"))?;
            part.parse::<u64>()
                .map_err(|_| format!("Invalid version '{value}': bad {name} number '{part}'"))
        };
        let major = next("major")?;
        let minor = next("minor")?;
        let patch = next("patch")?;
        if parts.next().is_some() {
            return Err(format!("Invalid version '{value}': too many parts"));
        }
        let pre = match pre_text {
            Some(text) if !text.is_empty() => {
                let parts: Vec<String> = text.split('.').map(|p| p.to_string()).collect();
                if parts.iter().any(|p| p.is_empty()) {
                    return Err(format!("Invalid version '{value}': empty prerelease part"));
                }
                parts
            }
            _ => Vec::new(),
        };
        Ok(Self {
            major,
            minor,
            patch,
            pre,
        })
    }

    fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }
}

impl std::fmt::Display for SemVer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if !self.pre.is_empty() {
            write!(f, "-{}", self.pre.join("."))?;
        }
        Ok(())
    }
}

fn compare_prerelease_identifiers(left: &str, right: &str) -> Ordering {
    let left_numeric = !left.is_empty() && left.bytes().all(|b| b.is_ascii_digit());
    let right_numeric = !right.is_empty() && right.bytes().all(|b| b.is_ascii_digit());
    match (left_numeric, right_numeric) {
        (true, true) => {
            let left_trimmed = left.trim_start_matches('0');
            let right_trimmed = right.trim_start_matches('0');
            left_trimmed
                .len()
                .cmp(&right_trimmed.len())
                .then_with(|| left_trimmed.cmp(right_trimmed))
        }
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => left.cmp(right),
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then_with(|| self.minor.cmp(&other.minor))
            .then_with(|| self.patch.cmp(&other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => {
                    for (l, r) in self.pre.iter().zip(other.pre.iter()) {
                        let order = compare_prerelease_identifiers(l, r);
                        if order != Ordering::Equal {
                            return order;
                        }
                    }
                    self.pre.len().cmp(&other.pre.len())
                }
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Debug)]
struct Asset {
    name: String,
    url: String,
}

#[derive(Clone, Debug)]
struct Release {
    tag: String,
    version: SemVer,
    prerelease: bool,
    assets: Vec<Asset>,
}

impl Release {
    fn asset_url(&self, name: &str) -> Option<&str> {
        self.assets
            .iter()
            .find(|asset| asset.name == name)
            .map(|asset| asset.url.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Channel {
    Auto,
    Stable,
    Prerelease,
}

impl Channel {
    fn parse(value: &str) -> Result<Self, String> {
        match value.to_ascii_lowercase().as_str() {
            "auto" => Ok(Channel::Auto),
            "stable" => Ok(Channel::Stable),
            "prerelease" => Ok(Channel::Prerelease),
            other => Err(format!(
                "Unknown channel '{other}'. Use stable, prerelease, or auto."
            )),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Channel::Auto => "auto",
            Channel::Stable => "stable",
            Channel::Prerelease => "prerelease",
        }
    }
}

struct Options {
    check: bool,
    version: Option<String>,
    channel: Channel,
    yes: bool,
    from: Option<PathBuf>,
    sha256: Option<String>,
    help: bool,
}

/// Print help for `lama update` / `lama help update`.
pub fn print_help() {
    println!(
        "Usage: lama update [OPTIONS]\n\n\
Update Lama from GitHub Releases.\n\n\
Options:\n  \
--check                Check for a newer release without installing it\n  \
--version <tag>        Install or switch to a specific release (for example v0.1.6-s4nsnf)\n  \
--channel <name>       stable, prerelease, or auto (default: auto)\n  \
--yes, -y              Do not ask for confirmation\n  \
--from <archive>       Install from a local release archive (no network)\n  \
--sha256 <hex>         Expected SHA-256 for --from when no SHA256SUMS.txt is next to it\n  \
-h, --help             Show this help\n\n\
The auto channel uses the newest stable release when one exists, and falls\n\
back to the newest prerelease when a repository has only prereleases."
    );
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        check: false,
        version: None,
        channel: Channel::Auto,
        yes: false,
        from: None,
        sha256: None,
        help: false,
    };
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        let mut next_value = |name: &str| -> Result<String, String> {
            index += 1;
            args.get(index)
                .cloned()
                .ok_or_else(|| format!("Option {name} requires a value."))
        };
        match arg {
            "--check" => options.check = true,
            "--yes" | "-y" => options.yes = true,
            "--help" | "-h" => options.help = true,
            "--version" => options.version = Some(next_value("--version")?),
            "--channel" => options.channel = Channel::parse(&next_value("--channel")?)?,
            "--from" => options.from = Some(PathBuf::from(next_value("--from")?)),
            "--sha256" => options.sha256 = Some(next_value("--sha256")?),
            other => return Err(format!("Unknown option for 'lama update': {other}")),
        }
        index += 1;
    }
    Ok(options)
}

fn run_command_capture(program: &str, args: &[&str], context: &str) -> Result<Vec<u8>, String> {
    let output = Command::new(program).args(args).output().map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            format!(
                "{context}: '{program}' was not found on PATH. Install {program} and try again."
            )
        } else {
            format!("{context}: could not start '{program}': {error}")
        }
    })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "{context}: {program} exited with {}: {}",
            output.status,
            stderr.trim()
        ));
    }
    Ok(output.stdout)
}

fn fetch_releases() -> Result<Vec<Release>, String> {
    let body = run_command_capture(
        "curl",
        &[
            "-fsSL",
            "--retry",
            "3",
            "-H",
            "User-Agent: lama-updater",
            "-H",
            "Accept: application/vnd.github+json",
            RELEASES_URL,
        ],
        "Could not query GitHub Releases",
    )?;
    let text = String::from_utf8(body).map_err(|_| "Release list is not valid UTF-8.".to_string())?;
    parse_releases(&text)
}

fn parse_releases(text: &str) -> Result<Vec<Release>, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|error| format!("Bad release JSON: {error}"))?;
    let array = value
        .as_array()
        .ok_or_else(|| "Release list JSON is not an array.".to_string())?;
    let mut releases = Vec::new();
    for entry in array {
        if entry.get("draft").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        let Some(tag) = entry.get("tag_name").and_then(|v| v.as_str()) else {
            continue;
        };
        let Ok(version) = SemVer::parse(tag) else {
            continue;
        };
        let prerelease = entry
            .get("prerelease")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
            || version.is_prerelease();
        let assets = entry
            .get("assets")
            .and_then(|v| v.as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| {
                        Some(Asset {
                            name: item.get("name")?.as_str()?.to_string(),
                            url: item.get("browser_download_url")?.as_str()?.to_string(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        releases.push(Release {
            tag: tag.to_string(),
            version,
            prerelease,
            assets,
        });
    }
    Ok(releases)
}

fn newest_release<'a>(items: Vec<&'a Release>) -> Option<&'a Release> {
    items.into_iter().max_by(|a, b| a.version.cmp(&b.version))
}

fn select_release(releases: &[Release], channel: Channel) -> Option<&Release> {
    let stable: Vec<&Release> = releases
        .iter()
        .filter(|r| !r.prerelease && !r.version.is_prerelease())
        .collect();
    let prerelease: Vec<&Release> = releases.iter().filter(|r| r.prerelease).collect();
    match channel {
        Channel::Stable => newest_release(stable),
        Channel::Prerelease => newest_release(prerelease),
        Channel::Auto => newest_release(stable).or_else(|| newest_release(prerelease)),
    }
}

/// Map an OS and a Rust architecture name to a release asset name.
///
/// The asset names match `.github/workflows/release.yml`, `install.ps1`, and
/// `install.sh`:
///
/// ```text
/// windows-x64.zip   windows-x86.zip   windows-arm64.zip
/// linux-x64.tar.gz  linux-x86.tar.gz  linux-arm64.tar.gz
/// macos-arm64.tar.gz macos-x64.tar.gz
/// ```
fn asset_name_for(os: &str, arch: &str, version: &str) -> Result<String, String> {
    let short = match (os, arch) {
        ("windows", "x86_64") => "windows-x64.zip",
        ("windows", "x86") => "windows-x86.zip",
        ("windows", "aarch64") => "windows-arm64.zip",
        ("linux", "x86_64") => "linux-x64.tar.gz",
        ("linux", "x86") => "linux-x86.tar.gz",
        ("linux", "aarch64") => "linux-arm64.tar.gz",
        ("macos", "x86_64") => "macos-x64.tar.gz",
        ("macos", "aarch64") => "macos-arm64.tar.gz",
        _ => {
            return Err(format!(
                "No prebuilt release archive is published for {os}/{arch}."
            ));
        }
    };
    Ok(format!("lama-{version}-{short}"))
}

fn platform_asset_name(version: &str) -> Result<String, String> {
    asset_name_for(env::consts::OS, env::consts::ARCH, version)
}

fn download(url: &str, destination: &Path) -> Result<(), String> {
    let destination_text = destination.to_string_lossy().into_owned();
    run_command_capture(
        "curl",
        &[
            "-fsSL",
            "--retry",
            "3",
            "-H",
            "User-Agent: lama-updater",
            "-o",
            &destination_text,
            url,
        ],
        "Download failed",
    )
    .map(|_| ())
}

fn install_root() -> Result<PathBuf, String> {
    let exe = env::current_exe().map_err(|error| format!("Cannot locate lama executable: {error}"))?;
    let bin = exe
        .parent()
        .ok_or_else(|| "Cannot locate the bin directory of lama.".to_string())?;
    let in_bin = bin
        .file_name()
        .map(|name| name.to_string_lossy().eq_ignore_ascii_case("bin"))
        .unwrap_or(false);
    if !in_bin {
        return Err(
            "lama update must run from an installed layout (bin/lama with a sibling std/ directory)."
                .to_string(),
        );
    }
    let root = bin
        .parent()
        .ok_or_else(|| "Cannot locate the install root directory.".to_string())?
        .to_path_buf();
    if !root.join("std").is_dir() && !root.join("VERSION").is_file() {
        return Err(format!(
            "'{}' does not look like a Lama installation (missing std/ and VERSION).",
            root.display()
        ));
    }
    Ok(root)
}

fn installed_version(root: &Path) -> String {
    fs::read_to_string(root.join("VERSION"))
        .map(|text| text.trim().trim_start_matches('v').to_string())
        .ok()
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| INSTALLED_VERSION.to_string())
}

fn read_sums_hash(sums_text: &str, file_name: &str) -> Option<String> {
    for line in sums_text.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else { continue };
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let Some(name) = parts.next() else { continue };
        let name = name.trim_start_matches('*');
        let name = name.rsplit('/').next().unwrap_or(name);
        if name.eq_ignore_ascii_case(file_name) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let data = fs::read(path).map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
    Ok(sha256_hex(&data))
}

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_length = (data.len() as u64).wrapping_mul(8);
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_length.to_be_bytes());
    for chunk in message.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (index, word) in chunk.chunks_exact(4).enumerate() {
            w[index] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for index in 16..64 {
            let s0 = w[index - 15].rotate_right(7)
                ^ w[index - 15].rotate_right(18)
                ^ (w[index - 15] >> 3);
            let s1 = w[index - 2].rotate_right(17)
                ^ w[index - 2].rotate_right(19)
                ^ (w[index - 2] >> 10);
            w[index] = w[index - 16]
                .wrapping_add(s0)
                .wrapping_add(w[index - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for index in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[index])
                .wrapping_add(w[index]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut output = String::with_capacity(64);
    for word in h {
        output.push_str(&format!("{word:08x}"));
    }
    output
}

fn extract_archive(archive: &Path, destination: &Path) -> Result<(), String> {
    let is_zip = archive
        .extension()
        .map(|ext| ext.eq_ignore_ascii_case("zip"))
        .unwrap_or(false);
    if is_zip {
        let quote = |path: &Path| path.to_string_lossy().replace('\'', "''");
        let script = format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            quote(archive),
            quote(destination)
        );
        let output = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script])
            .output()
            .map_err(|error| format!("Cannot start PowerShell to extract the zip: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "Zip extraction failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        return Ok(());
    }
    let output = Command::new("tar")
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(destination)
        .output()
        .map_err(|error| format!("Cannot start tar to extract the archive: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "Archive extraction failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

fn payload_has_bin(dir: &Path) -> bool {
    let bin = dir.join("bin");
    bin.join("lama").is_file() || bin.join("lama.exe").is_file()
}

fn locate_payload(staging: &Path) -> Result<PathBuf, String> {
    if payload_has_bin(staging) {
        return Ok(staging.to_path_buf());
    }
    let mut candidates = Vec::new();
    if let Ok(entries) = fs::read_dir(staging) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && payload_has_bin(&path) {
                candidates.push(path);
            }
        }
    }
    match candidates.len() {
        1 => Ok(candidates.remove(0)),
        0 => Err("The archive does not contain bin/lama or bin/lama.exe.".to_string()),
        _ => Err("The archive contains more than one top-level application folder.".to_string()),
    }
}

fn copy_dir_all(source: &Path, destination: &Path) -> Result<(), String> {
    fs::create_dir_all(destination)
        .map_err(|error| format!("Cannot create {}: {error}", destination.display()))?;
    let entries =
        fs::read_dir(source).map_err(|error| format!("Cannot read {}: {error}", source.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("Cannot read directory entry: {error}"))?;
        let path = entry.path();
        let target = destination.join(entry.file_name());
        if path.is_dir() {
            copy_dir_all(&path, &target)?;
        } else {
            fs::copy(&path, &target)
                .map_err(|error| format!("Cannot copy to {}: {error}", target.display()))?;
        }
    }
    Ok(())
}

fn append_old(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".old");
    PathBuf::from(name)
}

fn cleanup_stale(root: &Path) {
    let bin = root.join("bin");
    if let Ok(entries) = fs::read_dir(&bin) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name.ends_with(".old") {
                let path = entry.path();
                if path.is_file() {
                    let _ = fs::remove_file(path);
                } else {
                    let _ = fs::remove_dir_all(path);
                }
            }
        }
    }
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with(".lama-update-backup-")
            {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}

fn restore_backup(
    root: &Path,
    backup: &Path,
    running_exe: &Path,
    old_exe: &Path,
    bin_was_created: bool,
) {
    let bin = root.join("bin");
    let std_dir = root.join("std");
    // Remove new files written into bin/, keeping the renamed running executable.
    if let Ok(entries) = fs::read_dir(&bin) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path == old_exe {
                continue;
            }
            let _ = if path.is_dir() {
                fs::remove_dir_all(&path)
            } else {
                fs::remove_file(&path)
            };
        }
    }
    // Put backed-up bin files back.
    let backup_bin = backup.join("bin");
    if let Ok(entries) = fs::read_dir(&backup_bin) {
        for entry in entries.flatten() {
            let target = bin.join(entry.file_name());
            let _ = fs::rename(entry.path(), target);
        }
    }
    // Restore std/.
    let _ = fs::remove_dir_all(&std_dir);
    let backup_std = backup.join("std");
    if backup_std.is_dir() {
        let _ = fs::rename(&backup_std, &std_dir);
    }
    // Restore root marker files.
    for name in ["LICENSE", "README.md", "VERSION"] {
        let target = root.join(name);
        let saved = backup.join(name);
        if saved.is_file() {
            let _ = fs::remove_file(&target);
            let _ = fs::rename(&saved, &target);
        } else {
            let _ = fs::remove_file(&target);
        }
    }
    if running_exe.exists() {
        let _ = fs::remove_file(running_exe);
    }
    if old_exe.exists() {
        let _ = fs::rename(old_exe, running_exe);
    }
    if bin_was_created {
        let _ = fs::remove_dir_all(&bin);
    }
}

fn apply_update(root: &Path, payload: &Path) -> Result<(), String> {
    cleanup_stale(root);
    let bin = root.join("bin");
    let staged_bin = payload.join("bin");
    let staged_std = payload.join("std");
    if !staged_bin.is_dir() || !staged_std.is_dir() {
        return Err("The update archive is missing bin/ or std/.".to_string());
    }
    let exe_name = if cfg!(windows) { "lama.exe" } else { "lama" };
    let exe_path = bin.join(exe_name);
    let running_exe = env::current_exe().map_err(|error| format!("Cannot locate running executable: {error}"))?;
    let running_is_target = running_exe.parent() == Some(bin.as_path())
        && running_exe
            .file_name()
            .map(|name| name.to_string_lossy().eq_ignore_ascii_case(exe_name))
            .unwrap_or(false);
    if !running_is_target {
        return Err(format!(
            "lama update must be run from the installation it updates ('{}').",
            exe_path.display()
        ));
    }
    let old_exe = append_old(&running_exe);
    let backup = root.join(format!(".lama-update-backup-{}", std::process::id()));
    let backup_bin = backup.join("bin");
    fs::create_dir_all(&backup_bin)
        .map_err(|error| format!("Cannot create backup directory: {error}"))?;
    let bin_existed = bin.is_dir();
    let _ = fs::remove_file(&old_exe);
    if let Err(error) = fs::rename(&running_exe, &old_exe) {
        let _ = fs::remove_dir_all(&backup);
        return Err(format!(
            "Cannot rename the running lama executable ({}). Close other lama processes and try again: {error}",
            running_exe.display()
        ));
    }
    let result = (|| -> Result<(), String> {
        // Move existing bin files (except the renamed running executable) into the backup.
        if let Ok(entries) = fs::read_dir(&bin) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path == old_exe {
                    continue;
                }
                fs::rename(&path, backup_bin.join(entry.file_name())).map_err(|error| {
                    format!("Cannot back up {}: {error}", path.display())
                })?;
            }
        }
        // Move std/ into the backup.
        if root.join("std").exists() {
            fs::rename(root.join("std"), backup.join("std"))
                .map_err(|error| format!("Cannot back up std/: {error}"))?;
        }
        // Move root marker files into the backup.
        for name in ["LICENSE", "README.md", "VERSION"] {
            let path = root.join(name);
            if path.exists() {
                fs::rename(&path, backup.join(name))
                    .map_err(|error| format!("Cannot back up {name}: {error}"))?;
            }
        }
        // Copy the new bin files into place.
        let entries = fs::read_dir(&staged_bin)
            .map_err(|error| format!("Cannot read staged bin/: {error}"))?;
        for entry in entries {
            let entry = entry.map_err(|error| format!("Cannot read staged bin entry: {error}"))?;
            let source = entry.path();
            let target = bin.join(entry.file_name());
            if source.is_dir() {
                copy_dir_all(&source, &target)?;
            } else {
                fs::copy(&source, &target).map_err(|error| {
                    format!("Cannot copy {} to {}: {error}", source.display(), target.display())
                })?;
            }
        }
        copy_dir_all(&staged_std, &root.join("std"))?;
        for name in ["LICENSE", "README.md", "VERSION"] {
            let source = payload.join(name);
            if source.is_file() {
                fs::copy(&source, root.join(name))
                    .map_err(|error| format!("Cannot copy {name}: {error}"))?;
            }
        }
        Ok(())
    })();
    if let Err(error) = result {
        restore_backup(root, &backup, &running_exe, &old_exe, !bin_existed);
        let _ = fs::remove_dir_all(&backup);
        return Err(error);
    }
    let _ = fs::remove_dir_all(&backup);
    // On Windows the renamed executable is still in use until this process exits;
    // cleanup_stale removes it on the next run.
    let _ = fs::remove_file(&old_exe);
    Ok(())
}

fn confirm(question: &str) -> bool {
    print!("{question} [y/N] ");
    let _ = io::stdout().flush();
    let mut answer = String::new();
    if io::stdin().read_line(&mut answer).is_err() {
        return false;
    }
    matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

fn run_check(options: &Options) -> Result<(), String> {
    let installed = SemVer::parse(INSTALLED_VERSION)?;
    let releases = fetch_releases()?;
    let latest: SemVer = if let Some(requested) = options.version.as_deref() {
        let wanted = SemVer::parse(requested)?;
        releases
            .iter()
            .find(|release| release.version == wanted)
            .map(|release| release.version.clone())
            .ok_or_else(|| format!("Release '{requested}' was not found in {REPO}."))?
    } else {
        let selected = select_release(&releases, options.channel).ok_or_else(|| {
            format!(
                "No {} release was found in {REPO}.",
                options.channel.label()
            )
        })?;
        if options.channel == Channel::Auto && selected.is_prerelease_or_marked() {
            // Only reachable when no stable release exists.
            eprintln!(
                "No stable release exists yet; using latest prerelease {}.",
                selected.tag
            );
        }
        selected.version.clone()
    };
    println!("Installed: {installed}");
    println!("Latest ({}): {latest}", options.channel.label());
    if latest > installed {
        println!("Update available: {installed} -> {latest}");
    } else {
        println!("Lama is up to date.");
    }
    Ok(())
}

impl Release {
    fn is_prerelease_or_marked(&self) -> bool {
        self.prerelease || self.version.is_prerelease()
    }
}

fn run_update(options: &Options) -> Result<(), String> {
    let root = install_root()?;
    let installed_text = installed_version(&root);
    let installed = SemVer::parse(&installed_text).ok();
    let temp_dir = env::temp_dir().join(format!("lama-update-{}", std::process::id()));
    if temp_dir.exists() {
        let _ = fs::remove_dir_all(&temp_dir);
    }
    fs::create_dir_all(&temp_dir)
        .map_err(|error| format!("Cannot create temporary directory: {error}"))?;
    let outcome = (|| -> Result<String, String> {
        let (archive_path, expected_hash, requested_version, source_label) = if let Some(local) =
            options.from.as_ref()
        {
            let archive = if local.is_absolute() {
                local.clone()
            } else {
                env::current_dir()
                    .map_err(|error| format!("Cannot resolve current directory: {error}"))?
                    .join(local)
            };
            if !archive.is_file() {
                return Err(format!("Archive not found: {}", archive.display()));
            }
            let file_name = archive
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .ok_or_else(|| "Archive path has no file name.".to_string())?;
            let hash = if let Some(hash) = options.sha256.as_ref() {
                hash.trim().to_ascii_lowercase()
            } else {
                let sums_path = archive
                    .parent()
                    .map(|parent| parent.join("SHA256SUMS.txt"))
                    .unwrap_or_else(|| PathBuf::from("SHA256SUMS.txt"));
                let sums = fs::read_to_string(&sums_path).map_err(|_| {
                    format!(
                        "No --sha256 was given and '{}' was not found next to the archive.",
                        sums_path.display()
                    )
                })?;
                read_sums_hash(&sums, &file_name).ok_or_else(|| {
                    format!("'{file_name}' is not listed in {}.", sums_path.display())
                })?
            };
            (
                archive,
                hash,
                options.version.clone(),
                "local archive".to_string(),
            )
        } else {
            let releases = fetch_releases()?;
            let release = if let Some(requested) = options.version.as_deref() {
                let wanted = SemVer::parse(requested)?;
                releases
                    .iter()
                    .find(|release| release.version == wanted)
                    .ok_or_else(|| format!("Release '{requested}' was not found in {REPO}."))?
            } else {
                let selected = select_release(&releases, options.channel).ok_or_else(|| {
                    format!(
                        "No {} release was found in {REPO}.",
                        options.channel.label()
                    )
                })?;
                if options.channel == Channel::Auto && selected.is_prerelease_or_marked() {
                    eprintln!(
                        "No stable release exists yet; using latest prerelease {}.",
                        selected.tag
                    );
                }
                selected
            };
            if options.version.is_none()
                && installed
                    .as_ref()
                    .is_some_and(|installed| release.version <= *installed)
            {
                return Ok(format!(
                    "Lama is already up to date (installed {installed_text}, latest {}). Use --version to switch releases.",
                    release.version
                ));
            }
            let version_text = release.version.to_string();
            let asset_name = platform_asset_name(&version_text)?;
            let asset_url = release.asset_url(&asset_name).ok_or_else(|| {
                format!(
                    "Release {} does not include the expected asset '{asset_name}'.",
                    release.tag
                )
            })?;
            let sums_url = release.asset_url("SHA256SUMS.txt").ok_or_else(|| {
                format!("Release {} does not include SHA256SUMS.txt.", release.tag)
            })?;
            let archive_path = temp_dir.join(&asset_name);
            download(asset_url, &archive_path)?;
            let sums_path = temp_dir.join("SHA256SUMS.txt");
            download(sums_url, &sums_path)?;
            let sums = fs::read_to_string(&sums_path)
                .map_err(|error| format!("Cannot read SHA256SUMS.txt: {error}"))?;
            let hash = read_sums_hash(&sums, &asset_name).ok_or_else(|| {
                format!("'{asset_name}' is not listed in the release SHA256SUMS.txt.")
            })?;
            (
                archive_path,
                hash,
                Some(version_text),
                format!("release {}", release.tag),
            )
        };

        let actual_hash = sha256_file(&archive_path)?;
        if actual_hash != expected_hash {
            return Err(format!(
                "SHA-256 mismatch for {}: expected {}, got {}",
                archive_path.display(),
                expected_hash,
                actual_hash
            ));
        }
        let extract_dir = temp_dir.join("extract");
        fs::create_dir_all(&extract_dir)
            .map_err(|error| format!("Cannot create extraction directory: {error}"))?;
        extract_archive(&archive_path, &extract_dir)?;
        let payload = locate_payload(&extract_dir)?;
        let staged_version_text = fs::read_to_string(payload.join("VERSION")).map_err(|_| {
            format!(
                "The archive from {source_label} is missing the VERSION marker."
            )
        })?;
        let staged_version_trimmed = staged_version_text.trim().trim_start_matches('v').to_string();
        let staged_version = SemVer::parse(&staged_version_trimmed)
            .map_err(|error| format!("The archive VERSION is invalid: {error}"))?;
        if let Some(requested) = requested_version.as_deref() {
            let wanted = SemVer::parse(requested)?;
            if staged_version != wanted {
                return Err(format!(
                    "The archive contains Lama {staged_version}, but {wanted} was requested."
                ));
            }
        }
        if options.from.is_none() {
            if let Some(requested) = requested_version.as_deref() {
                if SemVer::parse(requested)? != staged_version {
                    return Err(format!(
                        "The downloaded archive contains Lama {staged_version}, but release {requested} was expected."
                    ));
                }
            }
        }
        let target_text = staged_version.to_string();
        if !options.yes && options.from.is_none() {
            let prompt = format!(
                "Update Lama from {installed_text} to {target_text} in {}?",
                root.display()
            );
            if !confirm(&prompt) {
                return Ok("Update cancelled.".to_string());
            }
        }
        apply_update(&root, &payload)?;
        Ok(format!(
            "Updated Lama to {target_text} in {}. Open a new terminal to use the new binary.",
            root.display()
        ))
    })();
    let _ = fs::remove_dir_all(&temp_dir);
    outcome.map(|message| println!("{message}"))
}

/// Entry point for `lama update ...`. Returns the process exit code.
pub fn run(args: &[String]) -> i32 {
    let options = match parse_options(args) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("error: {error}");
            return 2;
        }
    };
    if options.help {
        print_help();
        return 0;
    }
    let result = if options.check {
        run_check(&options)
    } else {
        run_update(&options)
    };
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("error: {error}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_ordering() {
        let ordered = [
            "0.1.6-alpha.1",
            "0.1.6-s3nsnf",
            "0.1.6-s4nsnf",
            "0.1.6",
            "0.2.0-alpha",
            "0.2.0",
        ];
        for pair in ordered.windows(2) {
            let left = SemVer::parse(pair[0]).unwrap();
            let right = SemVer::parse(pair[1]).unwrap();
            assert!(left < right, "{} should be < {}", pair[0], pair[1]);
        }
    }

    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn asset_names_match_release_matrix() {
        for (os, arch, expected) in [
            ("windows", "x86_64", "lama-1.0.0-windows-x64.zip"),
            ("windows", "x86", "lama-1.0.0-windows-x86.zip"),
            ("windows", "aarch64", "lama-1.0.0-windows-arm64.zip"),
            ("linux", "x86_64", "lama-1.0.0-linux-x64.tar.gz"),
            ("linux", "x86", "lama-1.0.0-linux-x86.tar.gz"),
            ("linux", "aarch64", "lama-1.0.0-linux-arm64.tar.gz"),
            ("macos", "x86_64", "lama-1.0.0-macos-x64.tar.gz"),
            ("macos", "aarch64", "lama-1.0.0-macos-arm64.tar.gz"),
        ] {
            assert_eq!(asset_name_for(os, arch, "1.0.0").as_deref(), Ok(expected));
        }
        assert!(asset_name_for("linux", "riscv64", "1.0.0").is_err());
    }

    #[test]
    fn sums_parser_matches_file() {
        let first = "a".repeat(64);
        let second = "B".repeat(64);
        let sums = format!(
            "\n{first}  lama-0.1.6-windows-x64.zip\nnot-a-hash  other.zip\n{second} *dist/SHA256SUMS.txt\n"
        );
        assert_eq!(
            read_sums_hash(&sums, "lama-0.1.6-windows-x64.zip").as_deref(),
            Some(first.as_str())
        );
        let second_lower = second.to_ascii_lowercase();
        assert_eq!(
            read_sums_hash(&sums, "SHA256SUMS.txt").as_deref(),
            Some(second_lower.as_str())
        );
        assert_eq!(read_sums_hash(&sums, "missing.zip"), None);
    }
}
