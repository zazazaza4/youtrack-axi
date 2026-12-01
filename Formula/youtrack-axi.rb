class YoutrackAxi < Formula
  desc "Token-efficient YouTrack CLI for AI agents (AXI compliant)"
  homepage "https://github.com/zazazaza4/youtrack-axi"
  version "0.3.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/zazazaza4/youtrack-axi/releases/download/v#{version}/youtrack-axi-v#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "PENDING_RELEASE"
    end
    on_intel do
      url "https://github.com/zazazaza4/youtrack-axi/releases/download/v#{version}/youtrack-axi-v#{version}-x86_64-apple-darwin.tar.gz"
      sha256 "PENDING_RELEASE"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/zazazaza4/youtrack-axi/releases/download/v#{version}/youtrack-axi-v#{version}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "PENDING_RELEASE"
    end
    on_intel do
      url "https://github.com/zazazaza4/youtrack-axi/releases/download/v#{version}/youtrack-axi-v#{version}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "PENDING_RELEASE"
    end
  end

  def install
    bin.install "youtrack-axi"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/youtrack-axi --version")
  end
end
