class Telorama < Formula
  desc "OpenTelemetry-native, embed-first visualization engine and MCP Apps server"
  homepage "https://david-engelmann.github.io/telorama/"
  version "0.8.0"
  license "MIT OR Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/telorama/releases/download/v0.8.0/telorama-v0.8.0-aarch64-apple-darwin.tar.gz"
      sha256 "8efee43631843bd92131d9879aa9ca0ba3e84d9fc60847a5e00d919d5c93e036"
    else
      url "https://github.com/david-engelmann/telorama/releases/download/v0.8.0/telorama-v0.8.0-x86_64-apple-darwin.tar.gz"
      sha256 "13e3ee72e71b01908d3ba539671826848f971789dc72b37415406b051503b242"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/telorama/releases/download/v0.8.0/telorama-v0.8.0-aarch64-unknown-linux-musl.tar.gz"
      sha256 "e6b2ebbc926f834eede56a64cb540105a69f133a9548a99f0a8376552db40d46"
    else
      url "https://github.com/david-engelmann/telorama/releases/download/v0.8.0/telorama-v0.8.0-x86_64-unknown-linux-musl.tar.gz"
      sha256 "75aee0e4733677c4d91a679c4f71232731221ff10543d0450cbbd79ea6382363"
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
