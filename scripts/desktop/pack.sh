#!/usr/bin/env bash
# Builds OddSnap for Linux or macOS and makes what people download, and the files automatic updates use.
#
#   scripts/desktop/pack.sh linux-x64|linux-arm64|osx-arm64|osx-x64 [folder for the result]
#
# Linux packages can be made on every system, those for macOS only on a Mac. Needs the .NET SDK and
# "dotnet tool install -g vpk --version 0.0.1298".
#
# Without a certificate a Mac asks people to allow OddSnap in System Settings. To sign, set MAC_SIGN_APP and
# MAC_SIGN_INSTALLER to the names of the two Developer ID certificates, and MAC_NOTARY_PROFILE to a notarytool profile.
set -euo pipefail

rid=${1:?which system: linux-x64, linux-arm64, osx-arm64 or osx-x64}
cd "$(dirname "$0")/../.."
out=${2:-artifacts/$rid}
work=artifacts/build-$rid
version=$(sed -n 's:.*<Version>\(.*\)</Version>.*:\1:p' src/OddSnap/OddSnap.csproj | head -1)
processor=${rid#*-}

rm -rf "$work"
mkdir -p "$out"
dotnet publish src/OddSnap.Desktop -c Release -r "$rid" --self-contained -o "$work/publish"

options=(--packId JasperDevs.OddSnap --packVersion "$version" --packTitle OddSnap --packAuthors jasperdevs --mainExe OddSnap
    --channel "$rid" --runtime "$rid" --releaseNotes docs/CHANGELOG.md --outputDir "$out")

case $rid in
linux-*)
    vpk '[linux]' pack "${options[@]}" --packDir "$work/publish" --icon src/OddSnap.Desktop/Assets/oddsnap.png --categories 'Utility;Graphics'
    mv "$out"/*.AppImage "$out/App-OddSnap-Linux-$processor.AppImage"
    ;;
osx-*)
    app=$work/OddSnap.app
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    cp -R "$work/publish/." "$app/Contents/MacOS/"
    cp src/OddSnap.Desktop/Assets/oddsnap.icns "$app/Contents/Resources/"
    sed "s/@VERSION@/$version/" scripts/desktop/Info.plist > "$app/Contents/Info.plist"
    [ -z "${MAC_SIGN_APP:-}" ] || options+=(--signAppIdentity "$MAC_SIGN_APP")
    [ -z "${MAC_SIGN_INSTALLER:-}" ] || options+=(--signInstallIdentity "$MAC_SIGN_INSTALLER")
    [ -z "${MAC_NOTARY_PROFILE:-}" ] || options+=(--notaryProfile "$MAC_NOTARY_PROFILE")
    vpk pack "${options[@]}" --packDir "$app"
    mv "$out"/*-Setup.pkg "$out/App-OddSnap-Mac-$processor.pkg"
    mv "$out"/*-Portable.zip "$out/App-OddSnap-Mac-$processor.zip"
    ;;
*)
    echo "OddSnap has no package for $rid here." >&2
    exit 1
    ;;
esac

# The names of the downloads stay the same in every release, so that links to the newest one work.
full=OddSnap-Update-$version-$rid-full.nupkg
before=$(basename "$(ls "$out"/*-full.nupkg | grep -F -- "$version" | head -1)")
if [ "$before" != "$full" ]; then
    mv "$out/$before" "$out/$full"
    sed -i.bak "s/$before/$full/g" "$out/releases.$rid.json"
    rm "$out/releases.$rid.json.bak"
fi
ls -l "$out"
