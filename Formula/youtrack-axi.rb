class YoutrackAxi < Formula
  desc "Token-efficient YouTrack CLI for AI agents (AXI compliant)"
  homepage "https://github.com/zazazaza4/youtrack-axi"
  version "0.3.1"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/zazazaza4/youtrack-axi/releases/download/v#{version}/youtrack-axi-v#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "c4677606676e55ac7b331e130b527665a58887c682ee4270579d0da661757f5f"
    end
    on_intel do
      url "https://github.com/zazazaza4/youtrack-axi/releases/download/v#{version}/youtrack-axi-v#{version}-x86_64-apple-darwin.tar.gz"
      sha256 "aba4b88524cfb019832b4a9673dde03cbd393f8e11a97f9fd5b88df6a3a3faf5"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/zazazaza4/youtrack-axi/releases/download/v#{version}/youtrack-axi-v#{version}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "9d30ccf4a3ded0f829a63976d96cc7602a2b5c1c4c190d16b14ab61b5281a5b7"
    end
    on_intel do
      url "https://github.com/zazazaza4/youtrack-axi/releases/download/v#{version}/youtrack-axi-v#{version}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "3d3202222044c1881914b2a304c19b59525b0cd3ab314a0f18faec69fa6d3d91"
    end
  end

  def install
    bin.install "youtrack-axi"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/youtrack-axi --version")
  end
end
