#!/bin/sh
# Install jotjam: the program for this machine, from the project's releases, into ~/.local/bin.
#
#   curl -fsSL https://raw.githubusercontent.com/khumbal/jotjam/main/install.sh | sh
#
#   JOTJAM_VERSION=v0.0.1   a release other than the latest
#   JOTJAM_INSTALL_DIR=DIR  where to put it (default ~/.local/bin)
#   sh install.sh --dry-run   say what would be fetched, fetch nothing
set -eu

repo="khumbal/jotjam"
version="${JOTJAM_VERSION:-latest}"
dir="${JOTJAM_INSTALL_DIR:-$HOME/.local/bin}"

case "$(uname -s)" in
    Linux) os="unknown-linux-musl" ;;
    Darwin) os="apple-darwin" ;;
    *) echo "jotjam: no build for $(uname -s) (Linux and macOS only; on Windows use WSL)" >&2; exit 1 ;;
esac
case "$(uname -m)" in
    x86_64 | amd64) arch="x86_64" ;;
    arm64 | aarch64) arch="aarch64" ;;
    *) echo "jotjam: no build for $(uname -m): build it with cargo install --locked --git https://github.com/$repo" >&2; exit 1 ;;
esac
file="jotjam-$arch-$os"
if [ "$version" = latest ]; then
    url="https://github.com/$repo/releases/latest/download/$file"
else
    url="https://github.com/$repo/releases/download/$version/$file"
fi

if [ "${1:-}" = "--dry-run" ]; then
    echo "$url -> $dir/jotjam"
    exit 0
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
echo "jotjam: fetching $url"
curl -fsSL "$url" -o "$tmp/$file"
curl -fsSL "$url.sha256" -o "$tmp/$file.sha256"
# the checksum file names the file as the release built it
if command -v sha256sum >/dev/null 2>&1; then
    (cd "$tmp" && sha256sum -c "$file.sha256" >/dev/null)
else
    (cd "$tmp" && shasum -a 256 -c "$file.sha256" >/dev/null)
fi
mkdir -p "$dir"
chmod +x "$tmp/$file"
mv "$tmp/$file" "$dir/jotjam"
echo "jotjam: installed $dir/jotjam"
case ":$PATH:" in
    *":$dir:"*) ;;
    *) echo "jotjam: $dir is not on your PATH: add it, e.g.  export PATH=\"$dir:\$PATH\"" ;;
esac
echo "jotjam: next, a shelf for your notes:  jotjam init general ~/notes/general"
