#!/bin/bash
# Checks that apps, DMGs and updater archives are signed with a Developer ID certificate,
# notarized by Apple and carry the ticket. Also run it on the downloaded files of a draft
# release before publishing it: scripts/verify-notarized.sh ~/Downloads/Macheim_*
set -euo pipefail

work=$(mktemp -d)
mounted=
cleanup() {
  [ -z "$mounted" ] || hdiutil detach -quiet "$mounted" || true
  rm -rf "$work"
}
trap cleanup EXIT

fail() {
  echo "::error::$1"
  exit 1
}

# Gatekeeper also says "accepted" when it is turned off, so only the source counts.
gatekeeper() {
  local path=$1 said
  shift
  said=$(spctl -a -vv "$@" "$path" 2>&1) || true
  echo "$said"
  grep -qx "source=Notarized Developer ID" <<< "$said" || fail "Gatekeeper doesn't accept $path as notarized"
}

signature() {
  codesign --verify --deep --strict --verbose=2 "$1" || fail "The signature of $1 is not valid"
  about=$(codesign -dvv "$1" 2>&1)
  grep -E "^(Identifier|Authority|TeamIdentifier|Timestamp|CodeDirectory)" <<< "$about"
  grep -q "^Authority=Developer ID Application: " <<< "$about" || fail "$1 is not signed with a Developer ID certificate"
}

app() {
  signature "$1"
  grep -qE "flags=.*runtime" <<< "$about" || fail "$1 doesn't use the hardened runtime"
  gatekeeper "$1"
  xcrun stapler validate "$1" || fail "$1 carries no ticket"
}

[ $# -gt 0 ] || fail "Give the files to check"
for path in "$@"; do
  echo "== $path"
  case $path in
    *.app) app "$path" ;;
    *.app.tar.gz)
      into=$(mktemp -d "$work/archive.XXXX")
      tar -xzf "$path" -C "$into"
      app "$(ls -d "$into"/*.app)"
      ;;
    *.dmg)
      signature "$path"
      gatekeeper "$path" -t open --context context:primary-signature
      xcrun stapler validate "$path" || fail "$path carries no ticket"
      mounted=$(mktemp -d "$work/dmg.XXXX")
      hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mounted" "$path"
      app "$(ls -d "$mounted"/*.app)"
      hdiutil detach -quiet "$mounted"
      mounted=
      ;;
    *) echo "Not checked: only .app, .app.tar.gz and .dmg are" ;;
  esac
done
echo "All checked files are signed and notarized."
