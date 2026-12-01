class YoutrackAxi < Formula
  desc "Token-efficient YouTrack CLI for AI agents (AXI compliant)"
  homepage "https://github.com/zazazaza4/youtrack-axi"
  version "0.3.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/zazazaza4/youtrack-axi/releases/download/v#{version}/youtrack-axi-v#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "e8abcb4649cef2e10d1660d34f1de022a35c53854cae1882b9018fab7313cf12"
    end
    on_intel do
      url "https://github.com/zazazaza4/youtrack-axi/releases/download/v#{version}/youtrack-axi-v#{version}-x86_64-apple-darwin.tar.gz"
      sha256 "a38606baf848756ed8decc7eea09e07873a91ae7c9cce3cc02068dd2d456eefb"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/zazazaza4/youtrack-axi/releases/download/v#{version}/youtrack-axi-v#{version}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "fd45127a2dddc57a94f928e3b03228fc885fd2ca6e7207b7296aa7c27fa085de"
    end
    on_intel do
      url "https://github.com/zazazaza4/youtrack-axi/releases/download/v#{version}/youtrack-axi-v#{version}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "af7fe9e7bde0f5001ceb2702b76c6248a56eaafe0f745ad7ba04eebaf9220d3d"
    end
  end

  def install
    bin.install "youtrack-axi"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/youtrack-axi --version")
  end
end
