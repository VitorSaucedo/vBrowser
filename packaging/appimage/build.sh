#!/usr/bin/env bash
# Builds Vbrowser as an AppImage inside an Ubuntu 22.04 container (podman).
# Built there, the binary needs only glibc 2.35, so it runs on Linux Mint 21+,
# Ubuntu 22.04+, Debian 12+, Fedora and Arch. A binary built on a rolling
# distribution needs that distribution's newer glibc.
#
# Usage: packaging/appimage/build.sh
# Output: target/appimage/Vbrowser-<version>-x86_64.AppImage
#
# The first run compiles Servo, which takes tens of minutes and several GB.
# The container's Rust toolchain, Cargo cache and build stay in
# target/appimage/, so later runs only rebuild what changed.

set -euo pipefail

repo=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
work="$repo/target/appimage"
mkdir -p "$work"

podman run --rm \
  --volume "$repo:/src:ro" \
  --volume "$work:/work" \
  docker.io/library/ubuntu:22.04 \
  /src/packaging/appimage/inside.sh
