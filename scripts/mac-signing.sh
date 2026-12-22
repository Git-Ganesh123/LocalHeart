#!/usr/bin/env bash
# One time only: gets the Mac app signed and notarized, so macOS opens it
# without a warning. Needs an active Apple Developer Program membership.
# Run on your own Mac:  ./scripts/mac-signing.sh
# Your keys go from your Mac to GitHub's secret store, and nowhere else.
# Stopped halfway? Run it again. It picks up where you left off.
set -euo pipefail
umask 077
DIR="${LOCALHEART_SIGNING_DIR:-$HOME/.localheart-signing}"
DOWNLOADS="${LOCALHEART_DOWNLOADS:-$HOME/Downloads}"
REPO="Git-Ganesh123/localheart"
# The Mac's own openssl. Files from Homebrew's newer one can't be imported.
SSL=/usr/bin/openssl
say() { printf '\n\033[38;5;209m♥\033[0m %s\n' "$1"; }
fail() { say "$1"; exit 1; }
pause() { read -r -p "     Press Enter when done… "; }
# Newest file in Downloads matching a pattern (safe with spaces in names).
newest() { find "$DOWNLOADS" -maxdepth 1 -type f -name "$1" -exec ls -t {} + 2>/dev/null | head -n 1 || true; }

[ "$(uname)" = Darwin ] || fail "Run this one on your Mac."
mkdir -p "$DIR"

# 1. The certificate that says the app is yours.
if [ ! -f "$DIR/certificate.pem" ]; then
  if [ ! -f "$DIR/request.certSigningRequest" ]; then
    "$SSL" req -new -newkey rsa:2048 -nodes -sha256 -subj "/CN=LocalHeart" \
      -keyout "$DIR/certificate.key" -out "$DIR/request.certSigningRequest" 2>/dev/null
  fi
  cp "$DIR/request.certSigningRequest" "$DOWNLOADS/LocalHeart.certSigningRequest"
  say "1/3  Certificate. Apple's page is opening."
  echo "     Pick Developer ID Application, then Continue."
  echo "     If it asks for a Sub-CA, pick G2."
  echo "     Upload LocalHeart.certSigningRequest from Downloads, Continue, Download."
  open "https://developer.apple.com/account/resources/certificates/add"
  pause
  cer="$(newest 'developerID_application*.cer')"
  [ -n "$cer" ] || fail "No developerID_application.cer in Downloads yet. Download it, then run this again."
  "$SSL" x509 -inform DER -in "$cer" -out "$DIR/new.pem"
  [[ "$("$SSL" x509 -in "$DIR/new.pem" -noout -subject)" == *"Developer ID Application"* ]] \
    || fail "That's a different kind of certificate. Make a Developer ID Application one, then run this again."
  [ "$("$SSL" x509 -in "$DIR/new.pem" -noout -pubkey)" = "$("$SSL" rsa -in "$DIR/certificate.key" -pubout 2>/dev/null)" ] \
    || fail "That certificate was made from another request. Use LocalHeart.certSigningRequest, then run this again."
  mv "$DIR/new.pem" "$DIR/certificate.pem"
  rm -f "$DOWNLOADS/LocalHeart.certSigningRequest"
fi
say "Certificate ready."

# 2. The key that lets GitHub send each build to Apple for its check.
p8="$(find "$DIR" -name 'AuthKey_*.p8' | head -n 1)"
if [ -z "$p8" ]; then
  say "2/3  API key. App Store Connect is opening."
  echo "     Under Team Keys, click Request Access if it's there, then Generate API Key (or +)."
  echo "     Name: LocalHeart   Access: Developer"
  echo "     Click Download. Apple allows that only once."
  open "https://appstoreconnect.apple.com/access/integrations/api"
  pause
  found="$(newest 'AuthKey_*.p8')"
  [ -n "$found" ] || fail "No AuthKey file in Downloads yet. Download it, then run this again."
  # "AuthKey_ABC123 (1).p8" still holds key ABC123.
  id="$(basename "$found" | sed -E 's/^AuthKey_([A-Z0-9]+).*/\1/')"
  p8="$DIR/AuthKey_$id.p8"
  mv "$found" "$p8"
fi
KEY_ID="$(basename "$p8" .p8)"; KEY_ID="${KEY_ID#AuthKey_}"
if [ ! -f "$DIR/issuer" ]; then
  say "On that same page, copy the Issuer ID (above the list of keys)."
  read -r -p "     Paste it here: " issuer
  issuer="$(printf '%s' "$issuer" | tr -d '[:space:]')"
  [[ "$issuer" =~ ^[0-9a-fA-F]{8}(-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}$ ]] \
    || fail "That doesn't look like an Issuer ID (it has 36 characters). Run this again."
  printf '%s' "$issuer" > "$DIR/issuer"
fi
ISSUER="$(cat "$DIR/issuer")"
# Ask Apple whether the key works, if this Mac has Apple's tool for it.
if xcode-select -p >/dev/null 2>&1 && xcrun --find notarytool >/dev/null 2>&1; then
  if ! xcrun notarytool history --key "$p8" --key-id "$KEY_ID" --issuer "$ISSUER" >/dev/null; then
    rm -f "$DIR/issuer"
    fail "Apple didn't accept the key (reason above). New keys can take a few minutes. Run this again."
  fi
fi
say "API key ready."

# 3. Hand all five to GitHub.
PASS="$("$SSL" rand -hex 16)"
export PASS
"$SSL" pkcs12 -export -name LocalHeart -inkey "$DIR/certificate.key" -in "$DIR/certificate.pem" \
  -out "$DIR/certificate.p12" -passout env:PASS
trap 'rm -f "$DIR/certificate.p12"' EXIT
value() {
  case "$1" in
    APPLE_CERTIFICATE) "$SSL" base64 -A -in "$DIR/certificate.p12" ;;
    APPLE_CERTIFICATE_PASSWORD) printf '%s' "$PASS" ;;
    APPLE_API_ISSUER) printf '%s' "$ISSUER" ;;
    APPLE_API_KEY) printf '%s' "$KEY_ID" ;;
    APPLE_API_KEY_P8) cat "$p8" ;;
  esac
}
NAMES="APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_API_ISSUER APPLE_API_KEY APPLE_API_KEY_P8"
if command -v gh >/dev/null 2>&1 && gh auth status >/dev/null 2>&1; then
  for name in $NAMES; do value "$name" | gh secret set "$name" --repo "$REPO"; done
else
  say "3/3  GitHub is opening. Add five secrets there. Each one is copied for you."
  n=0
  for name in $NAMES; do
    n=$((n + 1))
    value "$name" | pbcopy
    open "https://github.com/$REPO/settings/secrets/actions/new"
    say "$n/5  Name: $name   Secret: paste. Click Add secret."
    pause
  done
  printf '' | pbcopy
fi
say "Done. The next release opens on any Mac without a warning."
echo "     Back up $DIR (a password manager is ideal)."
