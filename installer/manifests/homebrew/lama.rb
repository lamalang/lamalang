# Template only. This formula is not yet in homebrew-core or a tap.
# Replace the sha256 values with the entries from SHA256SUMS.txt.
class Lama < Formula
  desc "Compiler for the Lama programming language"
  homepage "https://github.com/lamalang/lamalang"
  version "0.1.6-s4nsnf"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/lamalang/lamalang/releases/download/v#{version}/lama-#{version}-macos-arm64.tar.gz"
      sha256 "REPLACE_WITH_SHA256_FROM_SHA256SUMS_TXT"
    end
    on_intel do
      url "https://github.com/lamalang/lamalang/releases/download/v#{version}/lama-#{version}-macos-x64.tar.gz"
      sha256 "REPLACE_WITH_SHA256_FROM_SHA256SUMS_TXT"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/lamalang/lamalang/releases/download/v#{version}/lama-#{version}-linux-arm64.tar.gz"
      sha256 "REPLACE_WITH_SHA256_FROM_SHA256SUMS_TXT"
    end
    on_intel do
      url "https://github.com/lamalang/lamalang/releases/download/v#{version}/lama-#{version}-linux-x64.tar.gz"
      sha256 "REPLACE_WITH_SHA256_FROM_SHA256SUMS_TXT"
    end
  end

  def install
    bin.install "bin/lama"
    (share/"lama").install "std"
    prefix.install "LICENSE", "README.md", "VERSION"
  end

  test do
    assert_match "lama #{version}", shell_output("#{bin}/lama --version")
  end
end
