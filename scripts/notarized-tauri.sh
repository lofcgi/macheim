#!/bin/bash
# The release workflow runs this instead of the Tauri CLI, with the same arguments. It builds
# Macheim signed with the Developer ID certificate and notarized by Apple, and it fails instead
# of falling back to the ad-hoc signature of local builds. The workflow uploads only what this
# script has checked.
#
# Tauri alone isn't enough: without the API key it only prints a warning and builds an app that
# isn't notarized, it ignores a failed stapling, and it never notarizes the DMG.
set -euo pipefail
cd "$(dirname "$0")/.."

missing=0
for name in APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_API_ISSUER APPLE_API_KEY APPLE_API_KEY_P8 TAURI_SIGNING_PRIVATE_KEY; do
  if [ -z "${!name:-}" ]; then
    echo "::error::The repository secret $name is missing. Nothing was built."
    missing=1
  fi
done
[ "$missing" = 0 ] || exit 1

private=$(mktemp -d)
trap 'rm -rf "$private"' EXIT
export APPLE_API_KEY_PATH="$private/AuthKey.p8"
(umask 077 && printf '%s\n' "$APPLE_API_KEY_P8" > "$APPLE_API_KEY_PATH")
unset APPLE_API_KEY_P8

notarytool() {
  xcrun notarytool "$@" --key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY" --issuer "$APPLE_API_ISSUER"
}
# A wrong key, or an agreement that has to be accepted, shows up before the long build.
echo "Checking the notarization key"
notarytool history --output-format json > /dev/null

target=
for ((i = 1; i < $#; i++)); do
  if [ "${!i}" = --target ]; then next=$((i + 1)); target=${!next}; fi
done
bundle="src-tauri/target/${target:+$target/}release/bundle"
rm -rf "$bundle"

# Overrides the "-" in tauri.conf.json. Tauri refuses a certificate of any other type.
APPLE_SIGNING_IDENTITY="Developer ID Application" npm run tauri -- "$@"

dmg=("$bundle"/dmg/*.dmg)
echo "Notarizing ${dmg[0]}"
field() { node -p 'JSON.parse(process.argv[1])[process.argv[2]] ?? ""' "$1" "$2" 2> /dev/null || true; }
# Apple can take half an hour. "submit --wait" gives up when the connection is lost for a moment,
# so this asks again and again, and only Apple's answer or five hours end it.
pause=${NOTARY_PAUSE:-30}
id=
for try in 1 2 3 4 5; do
  id=$(field "$(notarytool submit "${dmg[0]}" --output-format json)" id)
  [ -z "$id" ] || break
  echo "The upload failed (try $try)"
  sleep "$pause"
done
[ -n "$id" ] || { echo "::error::The DMG could not be sent to Apple"; exit 1; }
echo "Waiting for Apple, submission $id"
status=
for ((i = 0; i < 600; i++)); do
  status=$(field "$(notarytool info "$id" --output-format json)" status)
  case $status in "" | "In Progress") sleep "$pause" ;; *) break ;; esac
done
echo "Apple says: ${status:-nothing}"
if [ "$status" != Accepted ]; then
  echo "::error::Apple didn't accept the DMG: ${status:-no answer}"
  notarytool log "$id" || true
  exit 1
fi
xcrun stapler staple "${dmg[0]}"

scripts/verify-notarized.sh "$bundle/macos/Macheim.app" "$bundle/macos/Macheim.app.tar.gz" "${dmg[0]}"
