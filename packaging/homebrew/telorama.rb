class Telorama < Formula
  desc "OpenTelemetry-native, embed-first visualization engine and MCP Apps server"
  homepage "https://david-engelmann.github.io/telorama/"
  version "1.0.0"
  license "MIT OR Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/telorama/releases/download/v1.0.0/telorama-v1.0.0-aarch64-apple-darwin.tar.gz"
      sha256 "410db0ea4991c7987f84e7709bcbaee268da7527f987ea48fca515d3b85a18d4"
    else
      url "https://github.com/david-engelmann/telorama/releases/download/v1.0.0/telorama-v1.0.0-x86_64-apple-darwin.tar.gz"
      sha256 "b781c3e1128d2bcf4f433f1bcb85103f0a5dd2455224089edbed5ca16330fc93"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/telorama/releases/download/v1.0.0/telorama-v1.0.0-aarch64-unknown-linux-musl.tar.gz"
      sha256 "719d1dd53f9beca89f01e17f7d9c24db1a1e0a67b73e986b1788e62e18a7a4fa"
    else
      url "https://github.com/david-engelmann/telorama/releases/download/v1.0.0/telorama-v1.0.0-x86_64-unknown-linux-musl.tar.gz"
      sha256 "69667f0d0d92894fa289c1d4ff625f4bb6954d6433ffec477922295732d20b21"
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
