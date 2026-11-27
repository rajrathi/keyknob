#!/bin/bash
# Builds Keyknob on this Mac and installs it in /Applications.
#
#   ./packaging/macos/install-from-source.sh              # also installs Karabiner-Elements if missing
#   ./packaging/macos/install-from-source.sh --no-karabiner
#
# Needs: Xcode Command Line Tools and Homebrew. Installs Rust and Node with
# Homebrew if they're missing. A build made on this Mac isn't quarantined, so
# macOS opens it without the "unidentified developer" warning.
set -euo pipefail

want_karabiner=1
for a in "$@"; do
  case "$a" in
    --no-karabiner) want_karabiner=0 ;;
    -h|--help) sed -n '2,10p' "$0"; exit 0 ;;
    *) echo "unknown option: $a" >&2; exit 2 ;;
  esac
done

say() { printf '\n\033[1m==> %s\033[0m\n' "$*"; }
die() { printf '\n\033[31mError:\033[0m %s\n' "$*" >&2; exit 1; }

[ "$(uname -s)" = Darwin ] || die "this script is for macOS"
repo="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$repo"
[ -f crates/app/tauri.conf.json ] || die "run this from a Keyknob checkout"

if ! xcode-select -p >/dev/null 2>&1; then
  xcode-select --install || true
  die "install the Xcode Command Line Tools (a window just opened), then run this script again"
fi

command -v brew >/dev/null 2>&1 || die "install Homebrew first: https://brew.sh (one command), then run this script again"

say "Checking build tools"
command -v cargo >/dev/null 2>&1 || brew install rust
command -v npm >/dev/null 2>&1 || brew install node

say "Installing JavaScript packages"
npm ci --no-audit --no-fund

say "Building Keyknob (the first build takes a few minutes)"
npx tauri build --bundles app
built="target/release/bundle/macos/Keyknob.app"
[ -d "$built" ] || die "the build didn't produce $built"

say "Installing to /Applications"
upgrading=0
if [ -d /Applications/Keyknob.app ]; then
  upgrading=1
  pkill -f '/Applications/Keyknob.app/Contents/MacOS/' 2>/dev/null || true
  sleep 1
  rm -rf /Applications/Keyknob.app
fi
cp -R "$built" /Applications/
xattr -dr com.apple.quarantine /Applications/Keyknob.app 2>/dev/null || true
if [ "$upgrading" = 1 ]; then
  # A new build has a new signature: macOS keeps the old permission entries
  # but they no longer match. Clear them so Keyknob can ask again cleanly.
  tccutil reset Accessibility app.keyknob >/dev/null 2>&1 || true
  tccutil reset ListenEvent app.keyknob >/dev/null 2>&1 || true
fi

if [ "$want_karabiner" = 1 ] && [ ! -d /Applications/Karabiner-Elements.app ]; then
  say "Installing Karabiner-Elements (for the Globe key; macOS will ask for your password)"
  brew install --cask karabiner-elements || echo "Karabiner-Elements didn't install; you can do it later: brew install --cask karabiner-elements"
fi

say "Starting Keyknob"
open /Applications/Keyknob.app

cat <<'EOF'

Keyknob is installed. Next, in Keyknob:

  1. Mac keys tab → "Write to the keyboard" (with the USB-C cable plugged in)
  2. Mac keys tab → "Turn on Keyknob's Globe rule"
     (open Karabiner-Elements once first and allow what it asks)
  3. Knob tab → "Allow…" so the knob helper can work (Accessibility)

If macOS says Keyknob can't reach the keyboard, turn Keyknob on in
System Settings → Privacy & Security → Input Monitoring, then click Reconnect.
EOF
