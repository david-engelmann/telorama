class Telorama < Formula
  desc "OpenTelemetry-native, embed-first visualization engine and MCP Apps server"
  homepage "https://david-engelmann.github.io/telorama/"
  version "1.0.1"
  license "MIT OR Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/telorama/releases/download/v1.0.1/telorama-v1.0.1-aarch64-apple-darwin.tar.gz"
      sha256 "5cae9ac78f6aaa3a84f09d914ec1a2ff416f4b473b13275af0d6b3f98acf92c4"
    else
      url "https://github.com/david-engelmann/telorama/releases/download/v1.0.1/telorama-v1.0.1-x86_64-apple-darwin.tar.gz"
      sha256 "fbc5f32dbf654e65e6499b318c4ef7d8166f2cbaf08bc0277e9c4523c30f2b91"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/telorama/releases/download/v1.0.1/telorama-v1.0.1-aarch64-unknown-linux-musl.tar.gz"
      sha256 "f83118b2c24a0ff8d6a7c877c5d22d72d05d4dc6baa472ca267250fbb1d65755"
    else
      url "https://github.com/david-engelmann/telorama/releases/download/v1.0.1/telorama-v1.0.1-x86_64-unknown-linux-musl.tar.gz"
      sha256 "4b19f7a2fb7da2252ac171ba934e6b795fd9f102125bcab2769b919bacc95e14"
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
