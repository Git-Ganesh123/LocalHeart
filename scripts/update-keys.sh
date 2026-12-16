#!/usr/bin/env bash
# One time only: makes the key that signs in-app updates, and puts it on GitHub.
# Run on your own computer, in the repo folder:  ./scripts/update-keys.sh
# The private key never leaves your computer except to go into GitHub's secret store.
set -euo pipefail
cd "$(dirname "$0")/.."
KEY="$HOME/.tauri/localheart-update.key"
REPO="Git-Ganesh123/localheart"
say() { printf '\n\033[38;5;209m♥\033[0m %s\n' "$1"; }

if [ ! -f "$KEY" ]; then
  mkdir -p "$(dirname "$KEY")"
  npx tauri signer generate --ci -p "" -w "$KEY" >/dev/null
  say "Made your update key at $KEY. Back it up (a password manager is ideal): lose it and old installs can't update."
else
  say "Using your existing key at $KEY"
fi

if command -v gh >/dev/null 2>&1 && gh auth status >/dev/null 2>&1; then
  gh secret set TAURI_SIGNING_PRIVATE_KEY --repo "$REPO" < "$KEY"
  gh secret set TAURI_UPDATER_PUBKEY --repo "$REPO" < "$KEY.pub"
  say "Done. Both secrets are on GitHub. Next release will update itself."
  exit 0
fi

copy() { if command -v pbcopy >/dev/null; then pbcopy; elif command -v xclip >/dev/null; then xclip -selection clipboard; else cat; fi; }
URL="https://github.com/$REPO/settings/secrets/actions/new"
say "Opening GitHub. Add two secrets there."
(open "$URL" 2>/dev/null || xdg-open "$URL" 2>/dev/null || echo "Go to: $URL") &
copy < "$KEY"
say "1/2  Name: TAURI_SIGNING_PRIVATE_KEY   Secret: paste (it's on your clipboard). Click Add secret."
read -r -p "     Press Enter when done… "
copy < "$KEY.pub"
say "2/2  Click New repository secret. Name: TAURI_UPDATER_PUBKEY   Secret: paste. Click Add secret."
read -r -p "     Press Enter when done… "
printf '' | copy 2>/dev/null || true
say "Done. Next release will update itself."
