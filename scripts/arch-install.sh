#!/usr/bin/env bash
set -euo pipefail

echo "==> Installing system dependencies via pacman..."
DEPS=(
  sile
  luarocks
  poppler
  ttf-gentium-plus
  ttf-libertinus
  ttf-jetbrains-mono-nerd
)
if ! command -v cargo >/dev/null 2>&1; then
  DEPS+=(rust)
fi
if ! command -v pandoc >/dev/null 2>&1; then
  DEPS+=(pandoc)
fi
sudo pacman -S --needed --noconfirm "${DEPS[@]}"

echo "==> Checking resilient.sile via LuaRocks..."
LUA_VER=$(sile -q <<< "SILE.lua_version" 2>/dev/null || echo "5.1")
if ! luarocks --local --lua-version "$LUA_VER" show resilient.sile >/dev/null 2>&1; then
  echo "==> Installing resilient.sile (user-level)..."
  luarocks --local --lua-version "$LUA_VER" install resilient.sile
else
  echo "==> resilient.sile is already installed (user-level), skipping."
fi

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
