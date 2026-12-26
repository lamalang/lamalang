#!/usr/bin/env bash
# Builds the macOS release archive: installer/dist/lama-<version>-macos-<arch>.tar.gz
# Usage: package_macos.sh VERSION ARCH     (ARCH is arm64 or x64)
set -euo pipefail

version="${1:?usage: package_macos.sh VERSION ARCH}"
arch="${2:?usage: package_macos.sh VERSION ARCH}"
if [[ ! "$version" =~ ^[0-9A-Za-z][0-9A-Za-z.+~-]*$ ]]; then
  echo "Invalid package version: $version" >&2
  exit 2
fi
case "$arch" in
  arm64|x64) ;;
  *)
    echo "Invalid arch: $arch (use arm64 or x64)" >&2
    exit 2
    ;;
esac

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
dist="$repo_root/installer/dist"
compiler="${LAMA_BINARY:-$repo_root/target/release/lama}"
stdlib="$repo_root/src/std"

for required in "$compiler" "$stdlib/clib" "$repo_root/LICENSE" "$repo_root/README.md"; do
  if [[ ! -e "$required" ]]; then
    echo "Required release input is missing: $required" >&2
    exit 1
  fi
done

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$dist"

stage="$work/stage"
mkdir -p "$stage/bin"
install -m 0755 "$compiler" "$stage/bin/lama"
tar -C "$repo_root/src" -cf - \
  --exclude='*.o' --exclude='*.obj' --exclude='*.pyc' --exclude='__pycache__' \
  std | tar -C "$stage" -xf -
cp "$repo_root/LICENSE" "$stage/LICENSE"
cp "$repo_root/README.md" "$stage/README.md"
printf '%s\n' "$version" > "$stage/VERSION"

output="$dist/lama-$version-macos-$arch.tar.gz"
tar -C "$stage" -czf "$output" bin std LICENSE README.md VERSION
if [[ ! -f "$output" ]]; then
  echo "Missing expected output: $output" >&2
  exit 1
fi
echo "Created $output"
