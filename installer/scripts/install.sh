#!/bin/sh
# Lama installer for Linux and macOS.
#
# Remote install:
#   curl -fsSL https://raw.githubusercontent.com/lamalang/lamalang/master/installer/scripts/install.sh | sh
#
# Usage:
#   install.sh [--from ARCHIVE] [--version TAG] [--channel stable|prerelease|auto]
#              [--prefix DIR] [--sha256 HEX] [--uninstall] [--no-path]
#
# Environment fallbacks: LAMA_FROM, LAMA_VERSION, LAMA_CHANNEL, LAMA_INSTALL_DIR, LAMA_SHA256.
set -eu

REPO="${LAMA_REPO:-lamalang/lamalang}"
API_URL="https://api.github.com/repos/$REPO/releases?per_page=100"

FROM="${LAMA_FROM:-}"
VERSION="${LAMA_VERSION:-}"
CHANNEL="${LAMA_CHANNEL:-auto}"
PREFIX="${LAMA_INSTALL_DIR:-$HOME/.local/share/lama}"
SHA256="${LAMA_SHA256:-}"
UNINSTALL=0
NO_PATH=0

say() { printf '%s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

usage() {
  cat <<'EOF'
Usage: install.sh [OPTIONS]

Options:
  --from ARCHIVE       Install from a local release archive (.tar.gz)
  --version TAG        Install a specific release (for example v0.1.6-s4nsnf)
  --channel NAME       stable, prerelease, or auto (default: auto)
  --prefix DIR         Install directory (default: ~/.local/share/lama)
  --sha256 HEX         Expected SHA-256 for --from when no SHA256SUMS.txt is next to it
  --uninstall          Remove Lama from the install directory and the shell PATH
  --no-path            Do not edit shell startup files
  -h, --help           Show this help

The auto channel uses the newest stable release when one exists, and falls back
to the newest prerelease when no stable release exists yet.
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --from)
      [ $# -ge 2 ] || die "--from needs a value"
      FROM="$2"; shift 2 ;;
    --from=*) FROM="${1#*=}"; shift ;;
    --version)
      [ $# -ge 2 ] || die "--version needs a value"
      VERSION="$2"; shift 2 ;;
    --version=*) VERSION="${1#*=}"; shift ;;
    --channel)
      [ $# -ge 2 ] || die "--channel needs a value"
      CHANNEL="$2"; shift 2 ;;
    --channel=*) CHANNEL="${1#*=}"; shift ;;
    --prefix)
      [ $# -ge 2 ] || die "--prefix needs a value"
      PREFIX="$2"; shift 2 ;;
    --prefix=*) PREFIX="${1#*=}"; shift ;;
    --sha256)
      [ $# -ge 2 ] || die "--sha256 needs a value"
      SHA256="$2"; shift 2 ;;
    --sha256=*) SHA256="${1#*=}"; shift ;;
    --uninstall) UNINSTALL=1; shift ;;
    --no-path) NO_PATH=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) die "Unknown option: $1. Use --help for usage." ;;
  esac
done

CHANNEL="$(printf '%s' "$CHANNEL" | tr 'A-Z' 'a-z')"
case "$CHANNEL" in
  auto|stable|prerelease) ;;
  *) die "Unknown channel '$CHANNEL'. Use stable, prerelease, or auto." ;;
esac
VERSION="${VERSION#v}"

case "$PREFIX" in
  /*) ;;
  *) PREFIX="$(pwd)/$PREFIX" ;;
esac
while [ "${PREFIX%/}" != "$PREFIX" ] && [ "$PREFIX" != "/" ]; do
  PREFIX="${PREFIX%/}"
done
[ -n "$PREFIX" ] && [ "$PREFIX" != "/" ] || die "Refusing to use '/' as the install directory."

rewrite_without_block() {
  file="$1"
  output="$2"
  if [ -f "$file" ]; then
    awk '
      /^# >>> lama >>>$/ { skip = 1; next }
      /^# <<< lama <<<$/ { skip = 0; next }
      !skip { print }
    ' "$file" > "$output"
  else
    : > "$output"
  fi
}

remove_path_blocks() {
  for rc in "$HOME/.profile" "$HOME/.bashrc" "$HOME/.bash_profile" "$HOME/.zshrc" "$HOME/.config/fish/config.fish"; do
    [ -f "$rc" ] || continue
    grep -q '^# >>> lama >>>$' "$rc" 2>/dev/null || continue
    temp="${rc}.lama-tmp.$$"
    rewrite_without_block "$rc" "$temp"
    mv "$temp" "$rc"
  done
}

add_posix_block() {
  rc="$1"
  bin="$2"
  temp="${rc}.lama-tmp.$$"
  rewrite_without_block "$rc" "$temp"
  {
    if [ -s "$temp" ]; then printf '\n'; fi
    printf '# >>> lama >>>\n'
    printf 'case ":$PATH:" in\n'
    printf '  *":%s:"*) ;;\n' "$bin"
    printf '  *) export PATH="%s:$PATH" ;;\n' "$bin"
    printf 'esac\n'
    printf '# <<< lama <<<\n'
  } >> "$temp"
  mv "$temp" "$rc"
}

add_fish_block() {
  rc="$1"
  bin="$2"
  temp="${rc}.lama-tmp.$$"
  rewrite_without_block "$rc" "$temp"
  {
    if [ -s "$temp" ]; then printf '\n'; fi
    printf '# >>> lama >>>\n'
    printf 'if not contains -- %s $PATH\n' "'$bin'"
    printf '    set -gx PATH %s $PATH\n' "'$bin'"
    printf 'end\n'
    printf '# <<< lama <<<\n'
  } >> "$temp"
  mv "$temp" "$rc"
}

add_path() {
  bin="$PREFIX/bin"
  add_posix_block "$HOME/.profile" "$bin"
  for rc in "$HOME/.bashrc" "$HOME/.bash_profile" "$HOME/.zshrc"; do
    if [ -f "$rc" ]; then
      add_posix_block "$rc" "$bin"
    fi
  done
  fish_rc="$HOME/.config/fish/config.fish"
  if [ -f "$fish_rc" ] || [ -d "$HOME/.config/fish" ] || command -v fish >/dev/null 2>&1; then
    if [ -d "$HOME/.config/fish" ] || command -v fish >/dev/null 2>&1; then
      mkdir -p "$HOME/.config/fish"
      add_fish_block "$fish_rc" "$bin"
    fi
  fi
  say "Added $bin to PATH in your shell startup files. Open a new terminal to use 'lama'."
}

if [ "$UNINSTALL" -eq 1 ]; then
  remove_path_blocks
  if [ -d "$PREFIX" ]; then
    rm -rf "$PREFIX/bin" "$PREFIX/std"
    rm -f "$PREFIX/LICENSE" "$PREFIX/README.md" "$PREFIX/VERSION"
    for old in "$PREFIX"/.lama-backup-*; do
      if [ -e "$old" ]; then rm -rf "$old"; fi
    done
    rmdir "$PREFIX" 2>/dev/null || true
  fi
  say "Removed Lama from $PREFIX."
  exit 0
fi

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  elif command -v openssl >/dev/null 2>&1; then
    openssl dgst -sha256 "$1" | awk '{print $NF}'
  else
    die 'Need sha256sum, shasum, or openssl to verify the download.'
  fi
}

lookup_sums() {
  awk -v name="$2" '
    {
      line = $0
      sub(/\r$/, "", line)
      count = split(line, parts, /[ \t]+/)
      if (count >= 2 && length(parts[1]) == 64 && (parts[2] == name || parts[2] == ("*" name))) {
        print tolower(parts[1])
        exit
      }
    }
  ' "$1"
}

select_release() {
  # Reads the GitHub releases JSON from stdin.
  # Arguments: channel, wanted version (may be empty), asset name suffix.
  awk -v channel="$1" -v wanted="$2" -v suffix="$3" '
  function vercmp(a, b,    ca, pa, cb, pb, na, nb, i, xa, xb, x, y, n, r, xn, yn) {
    sub(/^[vV]/, "", a); sub(/^[vV]/, "", b)
    sub(/\+.*/, "", a); sub(/\+.*/, "", b)
    ca = a; pa = ""
    n = index(a, "-")
    if (n > 0) { ca = substr(a, 1, n - 1); pa = substr(a, n + 1) }
    cb = b; pb = ""
    n = index(b, "-")
    if (n > 0) { cb = substr(b, 1, n - 1); pb = substr(b, n + 1) }
    na = split(ca, xa, "."); nb = split(cb, xb, ".")
    for (i = 1; i <= 3; i++) {
      x = (i <= na) ? xa[i] + 0 : 0
      y = (i <= nb) ? xb[i] + 0 : 0
      if (x < y) return -1
      if (x > y) return 1
    }
    if (pa == "" && pb == "") return 0
    if (pa == "") return 1
    if (pb == "") return -1
    na = split(pa, xa, "."); nb = split(pb, xb, ".")
    r = (na < nb) ? na : nb
    for (i = 1; i <= r; i++) {
      x = xa[i]; y = xb[i]
      xn = (x ~ /^[0-9]+$/); yn = (y ~ /^[0-9]+$/)
      if (xn && yn) {
        x = x + 0; y = y + 0
        if (x < y) return -1
        if (x > y) return 1
      } else if (xn) {
        return -1
      } else if (yn) {
        return 1
      } else {
        if (x < y) return -1
        if (x > y) return 1
      }
    }
    if (na < nb) return -1
    if (na > nb) return 1
    return 0
  }
  { all = all $0 }
  END {
    n = length(all); depth = 0; rec = ""; count = 0; in_str = 0; esc = 0
    for (i = 1; i <= n; i++) {
      c = substr(all, i, 1)
      if (depth == 0) {
        if (c == "{") { depth = 1; rec = "{"; in_str = 0; esc = 0 }
        continue
      }
      rec = rec c
      if (in_str) {
        if (esc) esc = 0
        else if (c == "\\") esc = 1
        else if (c == "\"") in_str = 0
        continue
      }
      if (c == "\"") in_str = 1
      else if (c == "{") depth++
      else if (c == "}") {
        depth--
        if (depth == 0) { count++; records[count] = rec }
      }
    }
    best = 0; best_pre = 0
    for (r = 1; r <= count; r++) {
      rec = records[r]
      if (rec ~ /"draft":true/) continue
      if (!match(rec, /"tag_name":"[^"]*"/)) continue
      tag = substr(rec, RSTART + 12, RLENGTH - 13)
      ver = tag
      sub(/^[vV]/, "", ver)
      pre = ((rec ~ /"prerelease":true/) || (index(ver, "-") > 0)) ? 1 : 0
      archive = ""; sums = ""
      rest = rec
      while (match(rest, /"browser_download_url":"[^"]*"/)) {
        url = substr(rest, RSTART + 24, RLENGTH - 25)
        rest = substr(rest, RSTART + RLENGTH)
        name = url
        sub(/^.*\//, "", name)
        if (name == "SHA256SUMS.txt") sums = url
        else if (name == ("lama-" ver suffix)) archive = url
      }
      if (archive == "") continue
      tags[r] = tag; vers[r] = ver; arch[r] = archive; sumurl[r] = sums
      if (wanted != "") {
        if (vercmp(ver, wanted) == 0) best = r
      } else {
        if (pre == 0) {
          if (best == 0 || vercmp(ver, vers[best]) > 0) best = r
        } else {
          if (best_pre == 0 || vercmp(ver, vers[best_pre]) > 0) best_pre = r
        }
      }
    }
    if (wanted != "") chosen = best
    else if (channel == "stable") chosen = best
    else if (channel == "prerelease") chosen = best_pre
    else chosen = (best != 0) ? best : best_pre
    if (chosen == 0) exit 1
    printf "%s\n%s\n%s\n%s\n", tags[chosen], vers[chosen], arch[chosen], sumurl[chosen]
  }
  '
}

os_name="$(uname -s)"
arch_name="$(uname -m)"
case "$os_name:$arch_name" in
  Linux:x86_64|Linux:amd64) suffix='-linux-x64.tar.gz' ;;
  Linux:aarch64|Linux:arm64) suffix='-linux-arm64.tar.gz' ;;
  Linux:i386|Linux:i486|Linux:i586|Linux:i686) suffix='-linux-x86.tar.gz' ;;
  Darwin:arm64|Darwin:aarch64) suffix='-macos-arm64.tar.gz' ;;
  Darwin:x86_64) suffix='-macos-x64.tar.gz' ;;
  *) die "No prebuilt release archive is published for $os_name/$arch_name." ;;
esac

work="$(mktemp -d)"
trap 'rm -rf "$work"' 0 1 2 15

archive_path=""
expected=""
requested="$VERSION"

if [ -n "$FROM" ]; then
  case "$FROM" in
    /*) archive_path="$FROM" ;;
    *) archive_path="$(pwd)/$FROM" ;;
  esac
  [ -f "$archive_path" ] || die "Archive not found: $archive_path"
  archive_name="${archive_path##*/}"
  if [ -n "$SHA256" ]; then
    expected="$SHA256"
  else
    sums_path="$(dirname "$archive_path")/SHA256SUMS.txt"
    [ -f "$sums_path" ] || die "No --sha256 was given and '$sums_path' was not found next to the archive."
    expected="$(lookup_sums "$sums_path" "$archive_name")"
    [ -n "$expected" ] || die "'$archive_name' is not listed in $sums_path."
  fi
else
  command -v curl >/dev/null 2>&1 || die "curl is required to download releases."
  say "Finding the latest Lama release..."
  json="$(curl -fsSL --retry 3 -H 'User-Agent: lama-installer' -H 'Accept: application/vnd.github+json' "$API_URL")" \
    || die "Could not query GitHub Releases."
  out="$(printf '%s' "$json" | select_release "$CHANNEL" "$VERSION" "$suffix")" || true
  if [ -z "$out" ]; then
    if [ -n "$VERSION" ]; then
      die "Release '$VERSION' was not found in $REPO with a $os_name/$arch_name archive."
    fi
    die "No $CHANNEL release was found in $REPO with a $os_name/$arch_name archive."
  fi
  sel_tag="$(printf '%s\n' "$out" | sed -n '1p')"
  sel_ver="$(printf '%s\n' "$out" | sed -n '2p')"
  archive_url="$(printf '%s\n' "$out" | sed -n '3p')"
  sums_url="$(printf '%s\n' "$out" | sed -n '4p')"
  [ -n "$sums_url" ] || die "Release $sel_tag does not include SHA256SUMS.txt."
  archive_name="${archive_url##*/}"
  archive_path="$work/$archive_name"
  say "Downloading Lama $sel_ver ($sel_tag)..."
  curl -fsSL --retry 3 -H 'User-Agent: lama-installer' -o "$archive_path" "$archive_url" \
    || die "Download failed."
  curl -fsSL --retry 3 -H 'User-Agent: lama-installer' -o "$work/SHA256SUMS.txt" "$sums_url" \
    || die "Could not download SHA256SUMS.txt."
  expected="$(lookup_sums "$work/SHA256SUMS.txt" "$archive_name")"
  [ -n "$expected" ] || die "'$archive_name' is not listed in the release SHA256SUMS.txt."
  if [ -z "$requested" ]; then requested="$sel_ver"; fi
fi

expected="$(printf '%s' "$expected" | tr 'A-F' 'a-f')"
actual="$(sha256_of "$archive_path" | tr 'A-F' 'a-f')"
if [ "$actual" != "$expected" ]; then
  die "SHA-256 mismatch for $archive_path. Expected $expected, got $actual."
fi
say 'SHA-256 verified.'

extract="$work/extract"
mkdir -p "$extract"
tar -xzf "$archive_path" -C "$extract" || die "Could not extract $archive_path."

payload=""
if [ -f "$extract/bin/lama" ]; then
  payload="$extract"
else
  for dir in "$extract"/*; do
    if [ -d "$dir" ] && [ -f "$dir/bin/lama" ]; then
      [ -z "$payload" ] || die 'The archive contains more than one top-level application folder.'
      payload="$dir"
    fi
  done
fi
[ -n "$payload" ] || die 'The archive does not contain bin/lama.'
[ -f "$payload/std/.keep" ] || [ -d "$payload/std" ] || die 'The archive is missing std/.'

staged="$(tr -d '\r\n' < "$payload/VERSION" | sed 's/^[vV]//')" \
  || die 'The archive is missing the VERSION marker.'
staged="$(printf '%s' "$staged" | sed 's/[[:space:]]*$//')"
[ -n "$staged" ] || die 'The archive VERSION marker is empty.'
if [ -n "$requested" ]; then
  wanted="$(printf '%s' "$requested" | sed 's/^[vV]//')"
  if [ "$staged" != "$wanted" ]; then
    die "The archive contains Lama $staged, but $wanted was requested."
  fi
fi

backup="$PREFIX/.lama-backup-$$"

install_payload() {
  mkdir -p "$backup" || return 1
  for item in bin std LICENSE README.md VERSION; do
    if [ -e "$PREFIX/$item" ]; then
      mv "$PREFIX/$item" "$backup/$item" || return 1
    fi
  done
  cp -R "$payload/bin" "$PREFIX/bin" || return 1
  cp -R "$payload/std" "$PREFIX/std" || return 1
  for file in LICENSE README.md VERSION; do
    if [ -f "$payload/$file" ]; then
      cp "$payload/$file" "$PREFIX/$file" || return 1
    fi
  done
  chmod +x "$PREFIX/bin/lama" || return 1
  return 0
}

rollback_payload() {
  rm -rf "$PREFIX/bin" "$PREFIX/std"
  rm -f "$PREFIX/LICENSE" "$PREFIX/README.md" "$PREFIX/VERSION"
  for item in bin std LICENSE README.md VERSION; do
    if [ -e "$backup/$item" ]; then
      mv "$backup/$item" "$PREFIX/$item" || true
    fi
  done
  rm -rf "$backup"
}

mkdir -p "$PREFIX" || die "Could not create $PREFIX."
if ! install_payload; then
  rollback_payload
  die 'Install failed; previous files were restored.'
fi
rm -rf "$backup"

if [ "$NO_PATH" -eq 0 ]; then
  add_path
fi

if "$PREFIX/bin/lama" --version; then
  :
else
  say 'warning: Lama was installed, but lama --version failed.'
fi

compiler=""
for candidate in g++ clang++ clang gcc cc tcc; do
  if command -v "$candidate" >/dev/null 2>&1; then
    compiler="$(command -v "$candidate")"
    break
  fi
done
if [ -n "$compiler" ]; then
  say "Compiler found: $compiler"
else
  say 'warning: no C/C++ compiler (g++, clang++, gcc, cc, tcc) was found on PATH.'
  say 'Lama compiles programs with a C/C++ toolchain. Install one with your package manager, then open a new terminal.'
fi

say "Lama $staged installed to $PREFIX."
