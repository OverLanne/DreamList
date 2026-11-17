#!/bin/sh
# Development-only bundles for native UI verification, not distribution.
set -eu
probe=${1:-}
case "$probe" in
  editor|native_editor|video|cards) ;;
  *) echo 'Usage: scripts/bundle-probe.sh editor|native_editor|video|cards' >&2; exit 2 ;;
esac
cargo build --locked --example "$probe"
probe_bundle="target/${probe}.app"
mkdir -p "$probe_bundle/Contents/MacOS"
cp "target/debug/examples/$probe" "$probe_bundle/Contents/MacOS/$probe"
python3 - "$probe_bundle" "$probe" <<'PY'
import pathlib, plistlib, sys
bundle, name = sys.argv[1:]
pathlib.Path(bundle, 'Contents', 'Info.plist').write_bytes(plistlib.dumps({
 'CFBundleExecutable': name, 'CFBundleIdentifier': 'local.dreamlist.probe.'+name.replace('_','-'),
 'CFBundleName':name, 'CFBundlePackageType':'APPL', 'NSHighResolutionCapable':True,
}))
PY
codesign --force --sign - "$probe_bundle"
echo "$probe_bundle"
