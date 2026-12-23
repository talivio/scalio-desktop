#!/usr/bin/env bash
# Builds the Tauri app in tauri/ on macOS (universal .dmg) or Linux (.deb and AppImage).
#
#   tools/desktop/build.sh --channel beta|stable [--sign] [--publish]
#
# Output: dist/desktop with the packages, release.json and notes.md. TALIVIO_DESKTOP names the shell kit.
# macOS: SCALIO_MAC_SIGN_IDENTITY (Developer ID) is optional, and with it either SCALIO_NOTARY_PROFILE (notarytool
# keychain profile) or an App Store Connect API key (~/.appstoreconnect/private_keys/AuthKey_<id>.p8 and issuer_id)
# notarizes. Without an identity the app is signed ad hoc and only opens on this Mac.
# --sign makes the kit sign the update manifest, --publish also uploads it. The kit reads the key itself.
set -euo pipefail

channel='' sign=0 publish=0
while (($#)); do
    case "$1" in
        --channel) channel="${2:-}"; shift ;;
        --sign) sign=1 ;;
        --publish) publish=1 ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
    shift
done
[[ "$channel" == beta || "$channel" == stable ]] || { echo '--channel beta|stable' >&2; exit 2; }

repo="$(cd "$(dirname "$0")/../.." && pwd)"
tauri="$repo/tauri"
kit="${TALIVIO_DESKTOP:-$tauri/vendor/talivio-desktop}"
[[ -f "$kit/design/shell/react/src/index.ts" ]] || { echo 'shell kit not found: set TALIVIO_DESKTOP' >&2; exit 1; }
kit="$(cd "$kit" && pwd -P)"
dist="$repo/dist/desktop"
work="$dist/work"

version="$(node -p "require('$tauri/src-tauri/tauri.conf.json').version")"
if [[ "$channel" == stable && "$version" == *-* ]]; then echo "$version cannot go to the stable channel" >&2; exit 1; fi
commit="$(git -C "$repo" rev-parse --short=12 HEAD)"
if [[ -n "$(git -C "$repo" status --porcelain -- "$tauri")" ]]; then
    if ((publish)); then echo 'uncommitted changes in tauri/: commit them first' >&2; exit 1; fi
    commit+='-dirty'
fi
echo "Scalio $version | $channel | $commit"

rm -rf "$dist"
mkdir -p "$work"
export TALIVIO_CHANNEL="$channel" TALIVIO_DESKTOP="$kit"
cd "$tauri"
npm ci --no-audit --no-fund
npm run link-kit
npm run i18n:check
npm test
npm run build
node scripts/licenses.mjs --out "$work/THIRD-PARTY-LICENSES.txt"

sha256() { if command -v sha256sum >/dev/null; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi; }
compile() { # the target triple
    cargo build --release --locked -j 2 -p scalio-app --features tauri/custom-protocol --target "$1" \
        --manifest-path src-tauri/Cargo.toml
}

build_macos() {
    rustup target add aarch64-apple-darwin x86_64-apple-darwin
    export MACOSX_DEPLOYMENT_TARGET=12.0
    compile aarch64-apple-darwin
    compile x86_64-apple-darwin

    local app="$work/Scalio.app" contents="$work/Scalio.app/Contents"
    mkdir -p "$contents/MacOS" "$contents/Resources/engine"
    lipo -create -output "$contents/MacOS/Scalio" \
        src-tauri/target/{aarch64,x86_64}-apple-darwin/release/Scalio

    # Programs belong in MacOS, data in Resources: the notary service checks this.
    "$repo/tools/fetch-engine.sh" macos "$work/engine"
    mv "$work/engine/realesrgan-ncnn-vulkan" "$contents/MacOS/"
    cp -R "$work/engine/"* "$contents/Resources/engine/"
    cp "$work/THIRD-PARTY-LICENSES.txt" "$contents/Resources/"
    sed "s/__VERSION__/$version/g" packaging/macos/Info.plist > "$contents/Info.plist"

    local iconset="$work/Scalio.iconset" size
    mkdir -p "$iconset"
    for size in 16 32 128 256; do
        sips -z $size $size src-tauri/icons/icon.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
    done
    for size in 16 32 128; do
        sips -z $((size * 2)) $((size * 2)) src-tauri/icons/icon.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
    done
    iconutil -c icns "$iconset" -o "$contents/Resources/Scalio.icns"

    local identity="${SCALIO_MAC_SIGN_IDENTITY:-}" codesign=(codesign --force --sign -)
    [[ -n "$identity" ]] && codesign=(codesign --force --timestamp --options runtime --sign "$identity")
    "${codesign[@]}" "$contents/MacOS/realesrgan-ncnn-vulkan"
    "${codesign[@]}" "$app"
    codesign --verify --strict "$app"

    local dmg="$dist/Scalio_${version}_universal.dmg" stage="$work/dmg" device
    mkdir -p "$stage/.background"
    cp -R "$app" "$stage/"
    ln -s /Applications "$stage/Applications"
    tiffutil -cathidpicheck "$kit/design/installer/out/dmg-background.png" \
        "$kit/design/installer/out/dmg-background@2x.png" -out "$stage/.background/background.tiff"
    hdiutil create -quiet -volname Scalio -srcfolder "$stage" -fs HFS+ -format UDRW "$work/rw.dmg"
    device="$(hdiutil attach -readwrite -noverify -noautoopen "$work/rw.dmg" | awk '/^\/dev\// { print $1; exit }')"
    # The window layout needs Finder; without a desktop session the image is plain but complete.
    osascript <<'A' || echo 'warning: Finder did not lay out the disk image' >&2
tell application "Finder"
  tell disk "Scalio"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set bounds of container window to {200, 200, 860, 600}
    set options to the icon view options of container window
    set arrangement of options to not arranged
    set icon size of options to 96
    set background picture of options to file ".background:background.tiff"
    set position of item "Scalio.app" of container window to {180, 190}
    set position of item "Applications" of container window to {480, 190}
    update without registering applications
    delay 2
    close
  end tell
end tell
A
    sync
    hdiutil detach -quiet "$device"
    hdiutil convert -quiet "$work/rw.dmg" -format UDZO -imagekey zlib-level=9 -o "$dmg"

    if [[ -n "$identity" ]]; then "${codesign[@]}" "$dmg"; fi
    local notary=() key
    key="$(ls "$HOME"/.appstoreconnect/private_keys/AuthKey_*.p8 2>/dev/null | head -1 || true)"
    if [[ -n "${SCALIO_NOTARY_PROFILE:-}" ]]; then
        notary=(--keychain-profile "$SCALIO_NOTARY_PROFILE")
    elif [[ -n "$identity" && -n "$key" ]]; then
        local id="${key##*/AuthKey_}"
        notary=(--key "$key" --key-id "${id%.p8}" --issuer "$(tr -d '[:space:]' < "$HOME/.appstoreconnect/issuer_id")")
    fi
    if ((${#notary[@]})); then
        xcrun notarytool submit "$dmg" "${notary[@]}" --wait
        xcrun stapler staple "$dmg"
        xcrun stapler staple "$app"
        spctl -a -t exec -vv "$app"
    elif ((publish)); then
        echo 'not notarized: set SCALIO_MAC_SIGN_IDENTITY before --publish' >&2; exit 1
    fi

    # talivio.com knows x86_64 and aarch64 only: the same universal files go out under both names.
    local tarball="$work/payload.app.tar.gz" arch base
    COPYFILE_DISABLE=1 tar --no-mac-metadata --no-xattrs -czf "$tarball" -C "$work" Scalio.app
    targets='['
    for arch in aarch64 x86_64; do
        base="Scalio_${version}_${arch}"
        cp "$dmg" "$dist/$base.dmg"
        cp "$tarball" "$dist/$base.app.tar.gz"
        targets+="{\"os\":\"macos\",\"arch\":\"$arch\",\"file\":\"$base.app.tar.gz\",\"download_file\":\"$base.dmg\"},"
    done
    targets="${targets%,}]"
    rm "$dmg"
}

fetch() { # url, file, sha256
    [[ -f "$2" && "$(sha256 "$2")" == "$3" ]] || curl -fsSL --retry 3 -o "$2" "$1"
    [[ "$(sha256 "$2")" == "$3" ]] || { rm -f "$2"; echo "SHA-256 differs: $1" >&2; exit 1; }
}

build_linux() {
    compile x86_64-unknown-linux-gnu
    local stage="$work/scalio" deb="$work/deb" appdir="$work/Scalio.AppDir"
    mkdir -p "$stage"
    cp src-tauri/target/x86_64-unknown-linux-gnu/release/Scalio "$work/THIRD-PARTY-LICENSES.txt" "$stage/"
    "$repo/tools/fetch-engine.sh" linux "$stage/engine"

    mkdir -p "$deb/DEBIAN" "$deb/opt" "$deb/usr/bin" "$deb/usr/share/applications" "$deb/usr/share/icons/hicolor/256x256/apps"
    cp -R "$stage" "$deb/opt/scalio"
    ln -s /opt/scalio/Scalio "$deb/usr/bin/scalio"
    cp packaging/linux/scalio.desktop "$deb/usr/share/applications/"
    cp src-tauri/icons/icon.png "$deb/usr/share/icons/hicolor/256x256/apps/scalio.png"
    # In Debian's order "~" comes before the release it leads to: 0.4.0~beta.1 < 0.4.0.
    sed -e "s/__VERSION__/${version/-/\~}/" -e "s/__SIZE__/$(du -sk "$deb/opt" | cut -f1)/" \
        packaging/linux/control > "$deb/DEBIAN/control"
    dpkg-deb --root-owner-group -Zxz --build "$deb" "$dist/Scalio_${version}_x86_64.deb"

    local tools="${XDG_CACHE_HOME:-$HOME/.cache}/scalio-build"
    mkdir -p "$tools" "$appdir/usr/lib"
    fetch https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
        "$tools/appimagetool-1.9.1" ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
    fetch https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
        "$tools/type2-runtime-20251108" 2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
    # Emulators refuse to start a program that carries the AppImage mark (bytes 8-10 of the header): run a copy without it.
    cp "$tools/appimagetool-1.9.1" "$work/appimagetool"
    printf '\0\0\0' | dd of="$work/appimagetool" bs=1 seek=8 conv=notrunc status=none
    chmod +x "$work/appimagetool"
    cp -R "$stage" "$appdir/usr/lib/scalio"
    cp packaging/linux/AppRun packaging/linux/scalio.desktop "$appdir/"
    chmod 755 "$appdir/AppRun"
    cp src-tauri/icons/icon.png "$appdir/scalio.png"
    ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$work/appimagetool" --no-appstream \
        --runtime-file "$tools/type2-runtime-20251108" "$appdir" "$dist/Scalio_${version}_x86_64.AppImage"
    targets="[{\"os\":\"linux\",\"arch\":\"x86_64\",\"file\":\"Scalio_${version}_x86_64.AppImage\",\"download_file\":\"Scalio_${version}_x86_64.deb\"}]"
}

case "$(uname -s)" in
    Darwin) build_macos ;;
    Linux) build_linux ;;
    *) echo 'on Windows use tools/desktop/build.ps1' >&2; exit 2 ;;
esac

notes=null
if [[ -f "$repo/tools/desktop/notes/$version.md" ]]; then
    cp "$repo/tools/desktop/notes/$version.md" "$dist/notes.md"
    notes='"notes.md"'
fi
cat > "$dist/release.json" <<J
{ "app": "scalio", "version": "$version", "notes_file": $notes, "min_supported": null, "commit": "$commit", "targets": $targets }
J
rm -rf "$work"
for file in "$dist"/Scalio_*; do echo "$(sha256 "$file")  $(basename "$file")"; done

if ((sign || publish)); then
    arguments=(--release "$dist/release.json" --channel "$channel")
    if ((publish)); then arguments+=(--publish); fi
    node "$kit/tools/release.mjs" "${arguments[@]}"
fi
