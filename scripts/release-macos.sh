#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
if [ "$(uname -s)" != Darwin ] || [ "$(uname -m)" != arm64 ]; then
    echo 'Run this script on an Apple silicon Mac.' >&2
    exit 1
fi

app_id=local.dreamlist
minimum_macos=14.0
target=aarch64-apple-darwin
version=$(cargo metadata --locked --no-deps --format-version 1 | python3 -c '
import json, sys
packages = json.load(sys.stdin)["packages"]
print(next(package["version"] for package in packages if package["name"] == "dreamlist"))
')

MACOSX_DEPLOYMENT_TARGET="$minimum_macos" cargo build --locked --release \
    --target "$target" --target-dir target --bin dreamlist

output="$(pwd)/dist"
mkdir -p "$output"
work=$(mktemp -d "$output/.dreamlist.XXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM

payload="$work/payload"
app="$payload/DreamList.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 "target/$target/release/dreamlist" "$app/Contents/MacOS/dreamlist"
install -m 644 assets/icons/lucide/LICENSE "$app/Contents/Resources/Lucide-LICENSE.txt"
install -m 644 assets/fonts/OFL.txt "$app/Contents/Resources/NotoSans-OFL.txt"
jpeg_source=$(cargo metadata --locked --offline --format-version 1 --filter-platform "$target" | python3 -c '
import json, pathlib, sys
packages = json.load(sys.stdin)["packages"]
manifest = next(package["manifest_path"] for package in packages if package["name"] == "turbojpeg-sys")
print(pathlib.Path(manifest).parent / "libjpeg-turbo")
')
install -m 644 "$jpeg_source/LICENSE.md" "$app/Contents/Resources/libjpeg-turbo-LICENSE.md"
install -m 644 "$jpeg_source/README.ijg" "$app/Contents/Resources/libjpeg-turbo-README.ijg"

icon_source=assets/icons/open-book.png
iconset="$work/DreamList.iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
    doubled=$((size * 2))
    stem="icon_${size}x${size}"
    sips -z "$size" "$size" "$icon_source" --out "$iconset/$stem.png" >/dev/null
    sips -z "$doubled" "$doubled" "$icon_source" --out "$iconset/$stem@2x.png" >/dev/null
done
iconutil --convert icns --output "$app/Contents/Resources/DreamList.icns" "$iconset"

python3 - "$app" "$work/components.plist" "$app_id" "$version" "$minimum_macos" <<'PY'
import pathlib
import plistlib
import sys

app, components, identifier, version, minimum_macos = sys.argv[1:]
with pathlib.Path(app, "Contents", "Info.plist").open("wb") as info:
    plistlib.dump({
        "CFBundleIdentifier": identifier,
        "CFBundleName": "DreamList",
        "CFBundleDisplayName": "DreamList",
        "CFBundleExecutable": "dreamlist",
        "CFBundleIconFile": "DreamList.icns",
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
        "LSMinimumSystemVersion": minimum_macos,
        "LSArchitecturePriority": ["arm64"],
        "NSHighResolutionCapable": True,
    }, info)
with pathlib.Path(components).open("wb") as info:
    plistlib.dump([{
        "RootRelativeBundlePath": "DreamList.app",
        "BundleIsRelocatable": False,
        "BundleIsVersionChecked": False,
        "BundleHasStrictIdentifier": True,
        "BundleOverwriteAction": "upgrade",
    }], info)
PY

codesign --force --sign - "$app"
codesign --verify --strict "$app"

package="DreamList-$version-macos-arm64.pkg"
pkgbuild --root "$payload" --component-plist "$work/components.plist" \
    --identifier "$app_id" --version "$version" --install-location /Applications \
    "$work/$package"
pkgutil --payload-files "$work/$package"
mv -f "$work/$package" "$output/$package"
echo "$output/$package"
