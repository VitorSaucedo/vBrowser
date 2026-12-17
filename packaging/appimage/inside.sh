#!/usr/bin/env bash
# Runs inside the Ubuntu 22.04 container that build.sh starts: the source is
# at /src (read-only) and everything built goes to /work.

set -euo pipefail

# Tools fetched from the AppImage project, pinned by version and checksum.
readonly TOOL_URL=https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage
readonly TOOL_SHA256=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
readonly RUNTIME_URL=https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
readonly RUNTIME_SHA256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq --no-install-recommends \
  build-essential ca-certificates clang cmake curl file git pkg-config python3 \
  libegl1-mesa-dev libfontconfig1-dev libfreetype6-dev libwayland-dev \
  libx11-dev libxkbcommon-dev >/dev/null

# Rust, at the version rust-toolchain.toml pins, kept in /work between runs.
export RUSTUP_HOME=/work/rustup CARGO_HOME=/work/cargo
export PATH="$CARGO_HOME/bin:$PATH"
if [[ ! -x $CARGO_HOME/bin/rustup ]]; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs |
    sh -s -- -y --profile minimal --default-toolchain none --no-modify-path
fi

cd /src
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
CARGO_TARGET_DIR=/work/target cargo build --locked --release -p vb-app
binary=/work/target/release/vbrowser
echo "newest glibc symbol needed: $(objdump -T "$binary" | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -n 1)"

# Fetches a file unless a copy with the right checksum is already there.
fetch() {
  local url=$1 sum=$2 file=$3
  if [[ -f $file ]] && echo "$sum  $file" | sha256sum --check --quiet; then
    return
  fi
  curl --proto '=https' -sSfL -o "$file" "$url"
  echo "$sum  $file" | sha256sum --check --quiet
}
fetch "$TOOL_URL" "$TOOL_SHA256" /work/appimagetool
fetch "$RUNTIME_URL" "$RUNTIME_SHA256" /work/runtime
chmod +x /work/appimagetool

# The AppDir: everything else the browser needs is inside the binary. Graphics
# drivers, Wayland, X11 and fontconfig come from the user's system.
app=/work/AppDir
rm -rf "$app"
install -Dm755 "$binary" "$app/usr/bin/vbrowser"
install -Dm644 packaging/linux/vbrowser.desktop "$app/vbrowser.desktop"
install -Dm644 packaging/linux/vbrowser.svg "$app/vbrowser.svg"
install -Dm644 LICENSE "$app/usr/share/licenses/vbrowser/LICENSE"
ln -s usr/bin/vbrowser "$app/AppRun"

output="/work/Vbrowser-$version-x86_64.AppImage"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 /work/appimagetool --no-appstream \
  --runtime-file /work/runtime "$app" "$output"
echo "built $output"
