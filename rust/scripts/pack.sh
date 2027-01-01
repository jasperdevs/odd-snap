#!/usr/bin/env bash
# Builds OddSnap and makes what people download, and the files that automatic updates use.
#
#   rust/scripts/pack.sh win-x64|win-x86|win-arm64|linux-x64|linux-arm64|osx-arm64|osx-x64 <version> [folder for the result]
#
# Each system makes its own packages. Needs Rust and "dotnet tool install -g vpk --version 0.0.1298", which is only a tool
# for the packages: nothing of .NET is in them.
#
# On Windows LAST can be the -full.nupkg of the last release. Then there is also a small package of what changed since, which
# is all that apps of that version download.
#
# With STORE=<folder> it only puts the files for the Microsoft Store there, for scripts/msix/Build-Msix.ps1. That needs no vpk.
#
# Without a certificate a Mac asks people to allow OddSnap in System Settings. To sign, set MAC_SIGN_APP to the name of
# the "Developer ID Application" certificate and MAC_NOTARY_PROFILE to a notarytool profile, and MAC_KEYCHAIN when they
# are not in the usual keychain. On Windows, WINDOWS_SIGN is what signtool gets.
set -euo pipefail

rid=${1:?which system}
version=${2:?which version}
cd "$(dirname "$0")/../.."
out=${3:-artifacts/$rid}
work=artifacts/build-$rid
processor=${rid#*-}
assets=src/OddSnap.Desktop/Assets

case $rid in
win-x64) target=x86_64-pc-windows-msvc whisper=win-x64 ;;
win-x86) target=i686-pc-windows-msvc whisper=win-x86 ;;
win-arm64) target=aarch64-pc-windows-msvc whisper=win-arm64 ;;
linux-x64) target=x86_64-unknown-linux-gnu whisper=linux-x64 ;;
linux-arm64) target=aarch64-unknown-linux-gnu whisper=linux-arm64 ;;
osx-arm64) target=aarch64-apple-darwin whisper=macos-arm64 ;;
osx-x64) target=x86_64-apple-darwin whisper=macos-x64 ;;
*) echo "OddSnap has no package for $rid." >&2; exit 1 ;;
esac

# The portable copy has no installer that brings the C++ runtime, so the program has it inside.
if [[ $rid = win-* ]]; then
    flags=CARGO_TARGET_$(tr 'a-z-' 'A-Z_' <<< "$target")_RUSTFLAGS
    export "$flags=-C target-feature=+crt-static"
fi

rm -rf "$work"
mkdir -p "$out" "$work/publish"
# The oldest macOS that OddSnap starts on. Info.plist has it too.
export ODDSNAP_RELEASED=1 ODDSNAP_VERSION=$version MACOSX_DEPLOYMENT_TARGET=13.0
cargo build --manifest-path rust/Cargo.toml --locked --release -p oddsnap-windows --target "$target" --target-dir rust/target/released
ending=
[[ $rid != win-* ]] || ending=.exe
cp "rust/target/released/$target/release/oddsnap-rust$ending" "$work/publish/OddSnap$ending"
if [[ $rid = win-* ]] && grep -aqi 'vcruntime140[_1]*\.dll' "$work/publish/OddSnap.exe"; then
    echo "OddSnap.exe needs the C++ runtime, which a portable copy may not find." >&2
    exit 1
fi

if [[ $rid = linux-* ]]; then
    # What is started looks first whether the system has GTK and libadwaita. See rust/launcher.
    mv "$work/publish/OddSnap" "$work/publish/oddsnap-app"
    cargo build --manifest-path rust/Cargo.toml --locked --release -p oddsnap-launcher --target "$target" --target-dir rust/target/released
    cp "rust/target/released/$target/release/oddsnap-launcher" "$work/publish/OddSnap"
    rust/scripts/parts.sh "$work/publish/oddsnap-app" "$work/publish/parts"
fi

# The speech model of captions runs in a library of its own.
part() { # name, version, sha256, files in it, folder
    local package=$work/$1.nupkg sum here=${NUGET_PACKAGES:-$HOME/.nuget/packages}/$1/$2/$1.$2.nupkg
    [ -f "$here" ] && cp "$here" "$package" || curl -fsSL --retry 3 "https://api.nuget.org/v3-flatcontainer/$1/$2/$1.$2.nupkg" -o "$package"
    sum=$( (sha256sum "$package" 2>/dev/null || shasum -a 256 "$package") | cut -d' ' -f1 | tr -d '\\')
    [ "$sum" = "$3" ] || { echo "$1 is not the one that was tested." >&2; exit 1; }
    mkdir -p "$5"
    if command -v unzip > /dev/null; then
        unzip -q -j "$package" "$4" -d "$5"
    else
        # Git for Windows can come without it, and the tar of Windows reads these too.
        mkdir -p "$work/$1"
        "$SYSTEMROOT/System32/tar.exe" -xf "$(cygpath -w "$package")" -C "$(cygpath -w "$work/$1")"
        cp "$work/$1"/$4 "$5/"
    fi
}
# On Windows it is next to the program: a small update cannot bring files for a folder that was not there before.
speech=$work/publish/runtimes/$whisper
[[ $rid != win-* ]] || speech=$work/publish
part whisper.net.runtime 1.9.1 b5224f0dad44d5eb8233e5d83f4333a8a3fccadc77095f50f361f06d65e0736b "build/$whisper/*" "$speech"

# What runs the models of stickers. On Windows OddSnap downloads it when someone wants one.
# The Store does not want an app to download its own code, so there it is in the package. There is none for 32 bits.
onnx() { part microsoft.ml.onnxruntime "$1" "$2" "runtimes/$rid/native/$3" "$4"; }
all_onnx() { onnx "$1" "$2" 'libonnxruntime.*' "$work/publish/runtimes/$rid/native"; }
newest=(1.32.0 a9150bc2992cbbb6722070da9910e1ffa989a8bfc67bdd5bb8e745ca755641db)
case $rid in
win-x86) ;;
win-*) [ -z "${STORE:-}" ] || onnx "${newest[@]}" onnxruntime.dll "$work/publish" ;;
# The last one that still runs on Macs with a processor from Intel.
osx-x64) all_onnx 1.23.2 25fe172f7fcdf34f2b5b02c8b997f6b88abc282956849d4af4335af23d0c4e4a ;;
*) all_onnx "${newest[@]}" ;;
esac

options=(--packId JasperDevs.OddSnap --packVersion "$version" --packTitle OddSnap --packAuthors jasperdevs --mainExe "OddSnap$ending"
    --channel "$rid" --runtime "$rid" --releaseNotes docs/CHANGELOG.md --outputDir "$out")

# The libraries for captions and stickers need the C++ runtime too. They find it next to the program.
if [[ $rid = win-* ]]; then
    studio=$("$PROGRAMFILES (x86)/Microsoft Visual Studio/Installer/vswhere.exe" -products '*' -latest -property installationPath | tr -d '\r')
    redist=$(ls -d "$(cygpath "$studio")"/VC/Redist/MSVC/14.*/"$processor" | sort -V | tail -1)
    for library in msvcp140.dll vcruntime140.dll vcruntime140_1.dll vcomp140.dll; do
        grep -aqi "${library/./\\.}" "$work"/publish/*.dll || continue
        cp "$redist"/Microsoft.VC*/"$library" "$work/publish/"
    done
    [ -f "$work/publish/msvcp140.dll" ] && [ -f "$work/publish/vcruntime140.dll" ] || { echo "The C++ runtime is missing." >&2; exit 1; }
fi

if [ -n "${STORE:-}" ]; then
    mkdir -p "$STORE"
    cp -R "$work/publish/." "$STORE/"
    exit
fi

case $rid in
win-*)
    options+=(--icon src/OddSnap/Assets/oddsnap.ico --framework "vcredist143-$processor")
    [ -z "${WINDOWS_SIGN:-}" ] || options+=(--signParams "$WINDOWS_SIGN")
    # Velopack compares with what is in the folder.
    [ -z "${LAST:-}" ] || cp "$LAST" "$out/"
    vpk pack "${options[@]}" --packDir "$work/publish"
    if [ -n "${LAST:-}" ]; then
        rm "$out/$(basename "$LAST")"
        small=OddSnap-Update-$version-$rid-delta.nupkg
        made=$(basename "$(ls "$out"/*-delta.nupkg)")
        [ "$made" = "$small" ] || mv "$out/$made" "$out/$small"
        # The last release is not part of this one.
        python - "$out/releases.$rid.json" "$version" "$made" "$small" <<'PY'
import json, sys
file, version, made, small = sys.argv[1:]
about = json.load(open(file, encoding="utf-8-sig"))
about["Assets"] = [asset for asset in about["Assets"] if asset["Version"] == version]
for asset in about["Assets"]:
    if asset["FileName"] == made:
        asset["FileName"] = small
assert sorted(asset["Type"] for asset in about["Assets"]) == ["Delta", "Full"], about
json.dump(about, open(file, "w", encoding="utf-8"), ensure_ascii=False, separators=(",", ":"))
PY
    fi
    mv "$out"/*-Portable.zip "$out/App-OddSnap-Portable-$processor.zip"
    mv "$out"/*-Setup.exe "$out/App-OddSnap-Setup-$processor.exe"
    ;;
linux-*)
    vpk pack "${options[@]}" --packDir "$work/publish" --icon $assets/oddsnap.png --categories 'Utility;Graphics'
    mv "$out"/*.AppImage "$out/App-OddSnap-Linux-$processor.AppImage"
    ;;
osx-*)
    app=$work/OddSnap.app
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    cp -R "$work/publish/." "$app/Contents/MacOS/"
    # macOS gives its newest look, Liquid Glass, only to programs that say they were made for it.
    vtool -set-build-version macos 13.0 26.0 -replace -output "$app/Contents/MacOS/OddSnap" "$app/Contents/MacOS/OddSnap"
    cp $assets/oddsnap.icns "$app/Contents/Resources/"
    sed "s/@VERSION@/$version/" scripts/desktop/Info.plist > "$app/Contents/Info.plist"
    # "-" signs without a certificate, so that the program runs under the same rules everywhere.
    options+=(--noInst --signAppIdentity "${MAC_SIGN_APP:--}" --signEntitlements rust/scripts/OddSnap.entitlements)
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
