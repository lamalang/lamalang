#!/usr/bin/env bash
# Builds Linux release assets under installer/dist/:
#   lama-<version>-linux-<arch>.tar.gz
#   lama-<version>-linux-<arch>.deb   (x64 and arm64)
#   lama-<version>-linux-<arch>.rpm   (x64 and arm64)
#
# Usage: package_linux.sh VERSION [x64|x86|arm64]
#   ARCH is the distribution architecture name used in asset filenames.
#   Set LAMA_BINARY to the compiler path (default: target/release/lama).
set -euo pipefail

version="${1:?usage: package_linux.sh VERSION [x64|x86|arm64]}"
arch="${2:-x64}"
if [[ ! "$version" =~ ^[0-9A-Za-z][0-9A-Za-z.+~-]*$ ]]; then
  echo "Invalid package version: $version" >&2
  exit 2
fi

case "$arch" in
  x64)
    deb_arch="amd64"
    rpm_arch="x86_64"
    ;;
  arm64)
    deb_arch="arm64"
    rpm_arch="aarch64"
    ;;
  x86)
    deb_arch="i386"
    rpm_arch="i686"
    ;;
  *)
    echo "Invalid arch: $arch (use x64, arm64, or x86)" >&2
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

mkdir -p "$dist"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Copy src/std without compiler artifacts.
copy_std() {
  mkdir -p "$1"
  tar -C "$repo_root/src" -cf - \
    --exclude='*.o' --exclude='*.obj' --exclude='*.pyc' --exclude='__pycache__' \
    std | tar -C "$1" -xf -
}

# Standard payload layout: bin/lama, std/, LICENSE, README.md, VERSION.
stage="$work/stage"
mkdir -p "$stage/bin"
install -m 0755 "$compiler" "$stage/bin/lama"
copy_std "$stage"
cp "$repo_root/LICENSE" "$stage/LICENSE"
cp "$repo_root/README.md" "$stage/README.md"
printf '%s\n' "$version" > "$stage/VERSION"
tar -C "$stage" -czf "$dist/lama-$version-linux-$arch.tar.gz" \
  bin std LICENSE README.md VERSION
outputs=("$dist/lama-$version-linux-$arch.tar.gz")

# Debian and RPM packages are built for x64 and arm64. The x86 target is a
# tar.gz archive only.
if [[ "$arch" != "x86" ]]; then
  # Debian package.
  deb_root="$work/deb"
  mkdir -p "$deb_root/DEBIAN" "$deb_root/usr/bin" "$deb_root/usr/share/lama" "$deb_root/usr/share/doc/lama"
  install -m 0755 "$compiler" "$deb_root/usr/bin/lama"
  copy_std "$deb_root/usr/share/lama"
  cp "$repo_root/LICENSE" "$repo_root/README.md" "$deb_root/usr/share/doc/lama/"
  printf '%s\n' "$version" > "$deb_root/usr/share/doc/lama/VERSION"
  deb_version="${version//-/.}"
  cat > "$deb_root/DEBIAN/control" <<EOF
Package: lama
Version: $deb_version
Section: devel
Priority: optional
Architecture: $deb_arch
Depends: libc6, libgcc-s1, libstdc++6
Maintainer: Lama contributors
Description: Lama command-line compiler
 Headless compiler and standard library.
EOF
  dpkg-deb --build --root-owner-group "$deb_root" \
    "$dist/lama-$version-linux-$arch.deb" >/dev/null
  outputs+=("$dist/lama-$version-linux-$arch.deb")

  # RPM package.
  rpm_root="$work/rpmbuild"
  mkdir -p "$rpm_root"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}
  rpm_version="${version%%-*}"
  rpm_release="${version#"$rpm_version"}"
  rpm_release="${rpm_release#-}"
  if [[ "$rpm_release" == "$version" || -z "$rpm_release" ]]; then
    rpm_release="1"
  fi
  cat > "$rpm_root/SPECS/lama.spec" <<EOF
Name: lama
Version: $rpm_version
Release: $rpm_release
Summary: Lama command-line compiler
License: MIT
BuildArch: $rpm_arch
Requires: glibc, libgcc, libstdc++

%description
Headless compiler and standard library for Lama.

%install
mkdir -p %{buildroot}/usr/bin %{buildroot}/usr/share/lama %{buildroot}/usr/share/doc/lama
install -m 0755 "$compiler" %{buildroot}/usr/bin/lama
cp -a "$stdlib" %{buildroot}/usr/share/lama/std
rm -rf %{buildroot}/usr/share/lama/std/clib/*.o %{buildroot}/usr/share/lama/std/clib/*.obj
cp "$repo_root/LICENSE" "$repo_root/README.md" %{buildroot}/usr/share/doc/lama/
printf '%s\n' "$version" > %{buildroot}/usr/share/doc/lama/VERSION

%files
/usr/bin/lama
/usr/share/lama/std
/usr/share/doc/lama/LICENSE
/usr/share/doc/lama/README.md
/usr/share/doc/lama/VERSION
EOF
  rpmbuild --define "_topdir $rpm_root" -bb "$rpm_root/SPECS/lama.spec" >/dev/null
  rpm_file="$(find "$rpm_root/RPMS" -type f -name '*.rpm' -print -quit)"
  if [[ -z "$rpm_file" ]]; then
    echo "rpmbuild did not produce an RPM package" >&2
    exit 1
  fi
  cp "$rpm_file" "$dist/lama-$version-linux-$arch.rpm"
  outputs+=("$dist/lama-$version-linux-$arch.rpm")
fi

for output in "${outputs[@]}"; do
  if [[ ! -f "$output" ]]; then
    echo "Missing expected output: $output" >&2
    exit 1
  fi
  echo "Created $output"
done
