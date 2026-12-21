#!/usr/bin/env bash
# One-line setup for Mac and Linux: installs what's missing, then the npm packages.
# Usage, from the repo folder:  ./scripts/setup.sh
set -euo pipefail
cd "$(dirname "$0")/.."
say() { printf '\n\033[38;5;209m♥\033[0m %s\n' "$1"; }

case "$(uname -s)" in
  Darwin)
    if ! xcode-select -p >/dev/null 2>&1; then
      say "Installing Xcode command line tools. Click Install in the window that opens, then run this again."
      xcode-select --install || true
      exit 0
    fi ;;
  Linux)
    if ! pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
      say "Installing system libraries (asks for your password)"
      if command -v apt-get >/dev/null; then
        sudo apt-get update
        sudo apt-get install -y build-essential curl wget file pkg-config libssl-dev \
          libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libasound2-dev patchelf
      elif command -v dnf >/dev/null; then
        sudo dnf install -y webkit2gtk4.1-devel openssl-devel curl wget file libappindicator-gtk3-devel librsvg2-devel libxdo-devel alsa-lib-devel gcc gcc-c++ patchelf
        sudo dnf group install -y "c-development" || true
      elif command -v pacman >/dev/null; then
        sudo pacman -S --needed --noconfirm webkit2gtk-4.1 base-devel curl wget file openssl appmenu-gtk-module libappindicator-gtk3 librsvg xdotool alsa-lib patchelf
      else
        say "Please install WebKitGTK 4.1 for your system: https://tauri.app/start/prerequisites/"
        exit 1
      fi
    fi ;;
esac

if ! command -v cargo >/dev/null 2>&1; then
  say "Installing Rust"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
  # shellcheck disable=SC1091
  . "$HOME/.cargo/env"
fi

if ! command -v node >/dev/null 2>&1 || [ "$(node -p 'process.versions.node.split(".")[0]')" -lt 20 ]; then
  say "Node 20+ is needed. Get it from https://nodejs.org (or: brew install node), then run this again."
  exit 1
fi

say "Installing npm packages"
npm install

node scripts/doctor.mjs
say "Ready. Start the app with:  npm run app"
