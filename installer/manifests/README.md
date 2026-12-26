# Package manager manifest templates

These files are templates. They are **not** live on Scoop, winget, Homebrew,
or the Arch User Repository. Submit them after a release with the asset names
in this repository is published.

| Path | Target | Platforms |
| --- | --- | --- |
| `scoop/lama.json` | Scoop bucket | Windows x64, x86, arm64 |
| `winget/Lama.Lama*.yaml` | winget-pkgs | Windows x64, x86 |
| `homebrew/lama.rb` | Homebrew tap or core | macOS arm64/x64, Linux arm64/x64 |
| `arch/PKGBUILD` | AUR or official repositories | Arch Linux x86_64, aarch64, i686 |

All manifests use the release tag `v<version>` and the archive names built by
`.github/workflows/release.yml`. Replace every `REPLACE_WITH_SHA256_*` value
with the matching line from the release `SHA256SUMS.txt`.
