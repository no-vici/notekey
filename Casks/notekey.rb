cask "notekey" do
  version "0.1.2"
  sha256 "b9f0e353d3a8846cf7318939cfadab72bbf55aa1615164260a8c1b9299444726"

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
