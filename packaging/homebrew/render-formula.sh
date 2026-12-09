#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 2 ]]; then
  echo "usage: $0 <version> <sha256sums-file>" >&2
  exit 1
fi

VERSION="${1#v}"
SUMS_FILE="$2"

lookup_sha() {
  local target="$1"
  local archive="telorama-v${VERSION}-${target}.tar.gz"
  local digest
  digest="$(awk -v file="$archive" '$2 == file || $2 == ("./" file) { print $1 }' "$SUMS_FILE" | head -1)"
  if [[ -z "$digest" ]]; then
    echo "error: missing SHA256 for $archive in $SUMS_FILE" >&2
    exit 1
  fi
  printf '%s' "$digest"
}

SHA_MAC_ARM="$(lookup_sha aarch64-apple-darwin)"
SHA_MAC_X64="$(lookup_sha x86_64-apple-darwin)"
SHA_LINUX_ARM="$(lookup_sha aarch64-unknown-linux-musl)"
SHA_LINUX_X64="$(lookup_sha x86_64-unknown-linux-musl)"

cat <<EOF
class Telorama < Formula
  desc "OpenTelemetry-native, embed-first visualization engine and MCP Apps server"
  homepage "https://david-engelmann.github.io/telorama/"
  version "${VERSION}"
  license "MIT OR Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/telorama/releases/download/v${VERSION}/telorama-v${VERSION}-aarch64-apple-darwin.tar.gz"
      sha256 "${SHA_MAC_ARM}"
    else
      url "https://github.com/david-engelmann/telorama/releases/download/v${VERSION}/telorama-v${VERSION}-x86_64-apple-darwin.tar.gz"
      sha256 "${SHA_MAC_X64}"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/telorama/releases/download/v${VERSION}/telorama-v${VERSION}-aarch64-unknown-linux-musl.tar.gz"
      sha256 "${SHA_LINUX_ARM}"
    else
      url "https://github.com/david-engelmann/telorama/releases/download/v${VERSION}/telorama-v${VERSION}-x86_64-unknown-linux-musl.tar.gz"
      sha256 "${SHA_LINUX_X64}"
    end
  end

  def install
    bin.install "telorama"
    bin.install "telorama-mcp"
  end

  test do
    assert_match "telorama #{version}", shell_output("#{bin}/telorama --version")
  end
end
EOF
