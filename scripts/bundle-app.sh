#!/bin/sh
# Local development bundle; --demo uses isolated in-memory fixtures.
set -eu
case "${1:-}" in
  --media-test)
    app_name=DreamListMediaTest; app_id=local.dreamlist.mediatest; app_executable=media_shell
    cargo build --locked --example media_shell
    app_binary=target/debug/examples/media_shell
    ;;
  --editor-preview)
    app_name=DreamListEditorPreview; app_id=local.dreamlist.editorpreview; app_executable=rich_text_preview
    cargo build --locked --example rich_text_preview
    app_binary=target/debug/examples/rich_text_preview
    ;;
  --demo)
    app_name=DreamListDemo; app_id=local.dreamlist.demo; app_executable=shell
    cargo build --locked --example shell
    app_binary=target/debug/examples/shell
    ;;
  --library-test)
    app_name=DreamListLibraryTest; app_id=local.dreamlist.librarytest; app_executable=library_shell
    # Match production rendering and text shaping when evaluating animation timing.
    cargo build --release --locked --example library_shell
    app_binary=target/release/examples/library_shell
    ;;
  --release)
    app_name=DreamList; app_id=local.dreamlist.dev; app_executable=dreamlist
    cargo build --locked --release --bin dreamlist
    app_binary=target/release/dreamlist
    ;;
  '')
    app_name=DreamList; app_id=local.dreamlist.dev; app_executable=dreamlist
    cargo build --locked
    app_binary=target/debug/dreamlist
    ;;
  *) echo 'Usage: scripts/bundle-app.sh [--release|--demo|--library-test|--editor-preview|--media-test]' >&2; exit 2 ;;
esac
app_bundle="target/$app_name.app"
mkdir -p "$app_bundle/Contents/MacOS"
cp "$app_binary" "$app_bundle/Contents/MacOS/$app_executable"
python3 - "$app_bundle" "$app_name" "$app_id" "$app_executable" <<'PY'
import pathlib, plistlib, sys
bundle, name, identifier, executable = sys.argv[1:]
pathlib.Path(bundle, 'Contents', 'Info.plist').write_bytes(plistlib.dumps({
 'CFBundleExecutable': executable, 'CFBundleIdentifier': identifier,
 'CFBundleName': name, 'CFBundlePackageType': 'APPL', 'NSHighResolutionCapable': True,
}))
PY
mkdir -p "$app_bundle/Contents/Resources"
install -m 644 assets/icons/lucide/LICENSE "$app_bundle/Contents/Resources/Lucide-LICENSE.txt"
codesign --force --sign - "$app_bundle"
echo "$app_bundle"
