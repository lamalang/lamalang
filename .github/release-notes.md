## Install

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/lamalang/lamalang/master/installer/scripts/install.ps1 | iex
```

Linux and macOS:

```sh
curl -fsSL https://raw.githubusercontent.com/lamalang/lamalang/master/installer/scripts/install.sh | sh
```

To install a specific release, pass `-Version v0.1.6-s4nsnf` on Windows or
`--version v0.1.6-s4nsnf` on Linux and macOS. Existing installations can update
with `lama update`.

## Windows SmartScreen

Windows may display a SmartScreen warning for the installer, especially when it is unsigned or its publisher reputation is still being established. If you trust the downloaded file, select **More info** and then **Run anyway**.

## Checksums

Verify downloaded files against `SHA256SUMS.txt` with `sha256sum -c SHA256SUMS.txt` on Linux/macOS, or `Get-FileHash -Algorithm SHA256 <file>` in PowerShell.
