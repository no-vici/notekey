#!/usr/bin/env bash
set -euo pipefail

echo "==> Installing system dependencies via pacman..."
sudo pacman -S --needed --noconfirm \
  rust \
  sile \
  luarocks \
  pandoc \
  ttf-gentium-plus \
  ttf-libertinus \
  ttf-jetbrains-mono-nerd

echo "==> Installing resilient.sile via LuaRocks..."
LUA_VER=$(sile -q <<< "SILE.lua_version" 2>/dev/null || echo "5.1")
luarocks --local --lua-version "$LUA_VER" install resilient.sile || \
  sudo luarocks --lua-version "$LUA_VER" install resilient.sile

echo "==> Building notekey (release)..."
cargo build --release

echo "==> Installing binary to ~/.local/bin/notekey..."
mkdir -p "$HOME/.local/bin"
cp target/release/notekey "$HOME/.local/bin/notekey"
chmod +x "$HOME/.local/bin/notekey"

echo "==> Installing default templates to ~/.config/notekey/templates/..."
mkdir -p "$HOME/.config/notekey/templates"
cp -u templates/* "$HOME/.config/notekey/templates/"

echo ""
echo "Done! Make sure ~/.local/bin is in your PATH."
echo "Run 'notekey --help' or 'notekey init-book my-book' to get started."
