#!/usr/bin/env bash
set -euo pipefail

# Build release binaries for VietCalendar desktop and package for F-Launcher.
# Usage:
#   package-feco.sh --prebuilt <platform> <binary-or-app-bundle> <output-dir>
#   Prebuilt packaging requires Python 3.11+ and prints the resulting archive path.
#   ./apps/desktop/scripts/package-feco.sh [--targets "host|all|windows-x64,macos-arm64,macos-x64,linux-x64"]

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
APP_DIR="$ROOT_DIR/apps/desktop"
BUILD_DIR="${BUILD_DIR:-$ROOT_DIR/target/feco-build}"
DIST_DIR="${DIST_DIR:-$ROOT_DIR/target/feco-dist}"
MANIFEST="$APP_DIR/f-app.toml"
TARGETS="${1:-host}"

stage_common() {
  local dest="$1"
  mkdir -p "$dest/assets/fonts"
  cp "$APP_DIR/LICENSE" "$dest/LICENSE"
  cp "$APP_DIR/assets/vietcalendar-icon.svg" "$dest/assets/"
  cp "$APP_DIR/assets/vietcalendar-icon-128.png" "$dest/assets/"
  cp "$APP_DIR/assets/fonts/OFL-be-vietnam-pro.txt" "$dest/assets/fonts/"
}

if [ "$TARGETS" = "--prebuilt" ]; then
  platform="${2:?Specify a platform}"
  input="${3:?Specify the built executable or app bundle}"
  output_dir="${4:?Specify the output directory}"
  python_bin="$(command -v python || command -v python3)"
  archive_name="$("$python_bin" - "$MANIFEST" "$platform" <<'PY'
import sys
import tomllib
from pathlib import Path

manifest_path, platform = sys.argv[1:]
manifest = tomllib.loads(Path(manifest_path).read_text(encoding="utf-8"))
sys.stdout.write(f'{manifest["id"]}-{manifest["version"]}-{platform}.zip')
PY
)"
  mkdir -p "$output_dir"
  archive="$(cd "$output_dir" && pwd)/$archive_name"
  stage="$(mktemp -d)"
  trap 'rm -rf "$stage"' EXIT
  case "$platform" in
    windows-x64)
      stage_common "$stage"
      cp "$input" "$stage/vietcalendar-desktop.exe"
      shopt -s nullglob
      dlls=("$(dirname "$input")"/*.dll)
      if (( ${#dlls[@]} )); then
        cp "${dlls[@]}" "$stage/"
      fi
      ;;
    macos-arm64)
      cp -pR "$input" "$stage/VietCalendar.app"
      ;;
    linux-x64)
      stage_common "$stage"
      install -m 755 "$input" "$stage/vietcalendar-desktop"
      ;;
    *) echo "Unknown prebuilt platform: $platform" >&2; exit 1 ;;
  esac
  (cd "$stage" && "$python_bin" -m zipfile -c "$archive" *)
  printf '%s\n' "$archive"
  exit
fi

rm -rf "$BUILD_DIR" "$DIST_DIR"
mkdir -p "$BUILD_DIR" "$DIST_DIR"

build_host() {
  echo "==> Building host release binary..."
  cargo build --manifest-path "$ROOT_DIR/Cargo.toml" -p vietcalendar-desktop --release --locked
  local os_name arch_name
  os_name="$(uname -s)"
  arch_name="$(uname -m)"
  case "$os_name" in
    Linux*)
      local dest="$BUILD_DIR/linux-x64"
      mkdir -p "$dest"
      cp "$ROOT_DIR/target/release/vietcalendar-desktop" "$dest/"
      stage_common "$dest"
      ;;
    Darwin*)
      local f_arch="arm64"
      [ "$arch_name" = "x86_64" ] && f_arch="x64"
      local dest="$BUILD_DIR/macos-$f_arch"
      mkdir -p "$dest/VietCalendar.app/Contents/MacOS" "$dest/VietCalendar.app/Contents/Resources"
      cp "$ROOT_DIR/target/release/vietcalendar-desktop" "$dest/VietCalendar.app/Contents/MacOS/"
      stage_common "$dest"
      ;;
    MINGW*|MSYS*|CYGWIN*|Windows_NT*)
      local dest="$BUILD_DIR/windows-x64"
      mkdir -p "$dest"
      cp "$ROOT_DIR/target/release/vietcalendar-desktop.exe" "$dest/"
      stage_common "$dest"
      ;;
  esac
}

build_target() {
  local label="$1" triple="$2"
  echo "==> Building $label ($triple)..."
  cargo build --manifest-path "$ROOT_DIR/Cargo.toml" -p vietcalendar-desktop --release --locked --target "$triple"
  case "$label" in
    windows-x64)
      local dest="$BUILD_DIR/windows-x64"
      mkdir -p "$dest"
      cp "$ROOT_DIR/target/$triple/release/vietcalendar-desktop.exe" "$dest/"
      stage_common "$dest"
      ;;
    macos-arm64|macos-x64)
      local dest="$BUILD_DIR/$label"
      mkdir -p "$dest/VietCalendar.app/Contents/MacOS" "$dest/VietCalendar.app/Contents/Resources"
      cp "$ROOT_DIR/target/$triple/release/vietcalendar-desktop" "$dest/VietCalendar.app/Contents/MacOS/"
      stage_common "$dest"
      ;;
    linux-x64)
      local dest="$BUILD_DIR/linux-x64"
      mkdir -p "$dest"
      cp "$ROOT_DIR/target/$triple/release/vietcalendar-desktop" "$dest/"
      stage_common "$dest"
      ;;
  esac
}

if [ "$TARGETS" = "host" ]; then
  build_host
elif [ "$TARGETS" = "all" ]; then
  build_target "windows-x64" "x86_64-pc-windows-msvc"
  build_target "macos-arm64" "aarch64-apple-darwin"
  build_target "macos-x64" "x86_64-apple-darwin"
  build_target "linux-x64" "x86_64-unknown-linux-gnu"
else
  IFS=',' read -ra LIST <<< "$TARGETS"
  for item in "${LIST[@]}"; do
    case "$item" in
      windows-x64) build_target "windows-x64" "x86_64-pc-windows-msvc" ;;
      macos-arm64) build_target "macos-arm64" "aarch64-apple-darwin" ;;
      macos-x64) build_target "macos-x64" "x86_64-apple-darwin" ;;
      linux-x64) build_target "linux-x64" "x86_64-unknown-linux-gnu" ;;
      *) echo "Unknown target: $item" >&2; exit 1 ;;
    esac
  done
fi

FDEV_BIN="${FDEV_BIN:-$(command -v f-dev || true)}"
if [ -n "$FDEV_BIN" ]; then
  echo "==> Running f-dev validate..."
  "$FDEV_BIN" validate --manifest "$MANIFEST"
  # f-dev pack packages the platforms declared in f-app.toml (windows/macos) when present in BUILD_DIR.
  if [ -d "$BUILD_DIR/windows-x64" ] || [ -d "$BUILD_DIR/macos-arm64" ] || [ -d "$BUILD_DIR/macos-x64" ]; then
    echo "==> Running f-dev pack..."
    "$FDEV_BIN" pack --manifest "$MANIFEST" --package "$BUILD_DIR" --out "$DIST_DIR"
  else
    echo "==> Skipping f-dev pack (Linux-only host build; windows/macos bundles not in $BUILD_DIR)."
  fi
else
  echo "==> f-dev not found in PATH; skipping f-dev validate/pack."
fi

echo "==> Staged packages in $BUILD_DIR (output: $DIST_DIR)"
