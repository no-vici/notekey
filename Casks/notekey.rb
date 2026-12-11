cask "notekey" do
  version "0.1.1"
  sha256 "dd5ff60763361a1548687353e7788c949273f462f7f341bf32daa2c4b081e9f7"

  url "https://github.com/no-vici/notekey/releases/download/v#{version}/notekey-v#{version}-macos-universal.dmg"
  name "notekey"
  desc "Minimalist, Keyboard-First (Vim modal) Rust TUI Markdown Editor & Typesetting Orchestrator"
  homepage "https://github.com/no-vici/notekey"

  binary "notekey/notekey"

  caveats <<~EOS
    To install default typesetting templates, run:
      mkdir -p ~/.config/notekey/templates
      cp -r #{staged_path}/notekey/templates/* ~/.config/notekey/templates/
  EOS
end
