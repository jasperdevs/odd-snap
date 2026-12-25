#!/usr/bin/env bash
# Builds OddSnap for Linux or macOS and makes what people download, and the files automatic updates use.
#
#   scripts/desktop/pack.sh linux-x64|linux-arm64|osx-arm64|osx-x64 [folder for the result]
#
# Linux packages can be made on every system, those for macOS only on a Mac. Needs the .NET SDK and
# "dotnet tool install -g vpk --version 0.0.1298".
#
# Without a certificate a Mac asks people to allow OddSnap in System Settings. To sign, set MAC_SIGN_APP to the name of
# the "Developer ID Application" certificate and MAC_NOTARY_PROFILE to a notarytool profile, and MAC_KEYCHAIN when they
# are not in the usual keychain. scripts/desktop/setup-signing.sh gives GitHub what it needs for that.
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
    # macOS gives its newest look, Liquid Glass, only to programs that say they were made for it. This number is where
    # it looks, and the one of .NET is older. The first number is the oldest macOS that OddSnap starts on.
    vtool -set-build-version macos 12.0 26.0 -replace -output "$app/Contents/MacOS/OddSnap" "$app/Contents/MacOS/OddSnap"
    cp src/OddSnap.Desktop/Assets/oddsnap.icns "$app/Contents/Resources/"
    sed "s/@VERSION@/$version/" scripts/desktop/Info.plist > "$app/Contents/Info.plist"
    # "-" signs without a certificate, so that the program runs under the same rules everywhere.
    options+=(--noInst --signAppIdentity "${MAC_SIGN_APP:--}" --signEntitlements scripts/desktop/OddSnap.entitlements)
    [ -z "${MAC_NOTARY_PROFILE:-}" ] || options+=(--notaryProfile "$MAC_NOTARY_PROFILE")
    [ -z "${MAC_KEYCHAIN:-}" ] || options+=(--keychain "$MAC_KEYCHAIN")
    vpk pack "${options[@]}" --packDir "$app"

    # The download: a disk image with OddSnap and the Applications folder to drag it to.
    image=$out/App-OddSnap-Mac-$processor.dmg
    mkdir "$work/image"
    ditto -x -k "$out"/*-Portable.zip "$work/image"
    rm "$out"/*-Portable.zip
    ln -s /Applications "$work/image/Applications"
    # macOS sometimes still looks at the new files, and then it fails with "Resource busy".
    for try in 1 2 3 4 5; do
        hdiutil create -volname OddSnap -srcfolder "$work/image" -fs HFS+ -format ULFO -ov "$image" && break
        [ "$try" -lt 5 ] || exit 1
        sleep $((try * 5))
    done
    if [ -n "${MAC_SIGN_APP:-}" ]; then
        # The time comes from a server of Apple that sometimes doesn't answer.
        for try in 1 2 3 4 5; do
            codesign --force --sign "$MAC_SIGN_APP" --timestamp ${MAC_KEYCHAIN:+--keychain "$MAC_KEYCHAIN"} "$image" && break
            [ "$try" -lt 5 ] || exit 1
            sleep $((try * 15))
        done
    fi
    if [ -n "${MAC_NOTARY_PROFILE:-}" ]; then
        xcrun notarytool submit "$image" --wait --keychain-profile "$MAC_NOTARY_PROFILE" ${MAC_KEYCHAIN:+--keychain "$MAC_KEYCHAIN"}
        xcrun stapler staple "$image"
        spctl --assess --type open --context context:primary-signature --verbose "$image"
    fi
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
