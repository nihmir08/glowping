#!/bin/sh
# Everything that is needed to build the packages for Linux, on a bare Debian 12. Packages only run on systems that are at
# least as new as the one they were built on, so this is deliberately an old one. Needs root.
set -e
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq --no-install-recommends ca-certificates curl git build-essential pkg-config file patchelf rpm xdg-utils librsvg2-dev libgtk-3-dev libwebkit2gtk-4.1-dev libssl-dev libayatana-appindicator3-dev >/dev/null
if ! command -v node >/dev/null; then
  curl -fsSL https://deb.nodesource.com/setup_22.x | bash - >/dev/null
  apt-get install -y -qq nodejs >/dev/null
fi
if ! command -v cargo >/dev/null && [ ! -x "$HOME/.cargo/bin/cargo" ]; then
  curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable >/dev/null 2>&1
fi
PATH="$HOME/.cargo/bin:$PATH" rustup target add x86_64-unknown-linux-musl >/dev/null 2>&1
