#!/bin/bash
# Explicit opt-in: this submits the signed release to Apple's notary service.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ $# -ne 3 || "$1" != --submit || "$2" != "Developer ID Application: "* || -z "$3" ]]; then
    echo 'Usage: scripts/distribute.sh --submit "Developer ID Application: Name (TEAMID)" KEYCHAIN_PROFILE' >&2
    exit 2
fi
identity="$2"
profile="$3"
if ! security find-identity -v -p codesigning | grep -F "\"$identity\"" >/dev/null; then
    echo "Install the Developer ID Application certificate and its private key first." >&2
    exit 1
fi
xcrun --find notarytool >/dev/null
xcrun --find stapler >/dev/null
mkdir -p dist
out=$(mktemp -d "$PWD/dist/release.XXXXXX")
BUILD_MODE=release BUNDLE_PATH="$out/WaktuSholat.app" scripts/build.sh
cd "$out"
app=WaktuSholat.app
codesign --force --sign "$identity" --options runtime --timestamp "$app"
codesign --verify --strict --verbose=2 "$app"
ditto -c -k --keepParent "$app" submission.zip
xcrun notarytool submit submission.zip --keychain-profile "$profile" --wait --output-format plist > result.plist
if [[ "$(plutil -extract status raw result.plist)" != Accepted ]]; then
    plutil -p result.plist >&2
    exit 1
fi
xcrun stapler staple "$app"
xcrun stapler validate "$app"
codesign --verify --strict "$app"
spctl --assess --type execute --verbose "$app"
ditto -c -k --keepParent "$app" WaktuSholat.zip
shasum -a 256 WaktuSholat.zip > WaktuSholat.zip.sha256
printf 'Ready to share: %s/WaktuSholat.zip\n' "$out"
