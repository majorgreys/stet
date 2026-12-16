#!/bin/sh
# install.sh: put the latest released stet in ~/.local/bin (or the folder STET_BIN names).
#   curl -fsSL https://raw.githubusercontent.com/majorgreys/stet/main/install.sh | sh
# stet is one file and needs Rex. STET_URL names another address to download from.
set -eu

say() { echo "install.sh: $*" >&2; }

system=$(uname -s)
machine=$(uname -m)
if [ "$system" != Darwin ] || [ "$machine" != arm64 ]; then
  say "stet is built for macOS on Apple Silicon only (this is $system $machine)"
  exit 1
fi

url=${STET_URL:-https://github.com/majorgreys/stet/releases/latest/download/stet}
dir=${STET_BIN:-$HOME/.local/bin}
mkdir -p "$dir"

# The download goes beside its place and is moved there whole: a stet that is
# running is not written over, and a failure leaves nothing behind.
tmp=$(mktemp "$dir/.stet.XXXXXX")
trap 'rm -f "$tmp"' EXIT
if ! curl -fL --progress-bar -o "$tmp" "$url"; then
  say "could not download $url"
  exit 1
fi
chmod 755 "$tmp"
if ! version=$("$tmp" --version 2>/dev/null); then
  say "the file from $url does not run"
  exit 1
fi
mv -f "$tmp" "$dir/stet"

case ":$PATH:" in
  *":$dir:"*) ;;
  *)
    echo "$dir is not on your PATH. Add it with:"
    echo "  export PATH=\"$dir:\$PATH\""
    ;;
esac
if ! command -v rex >/dev/null 2>&1; then
  echo "stet needs Rex, and there is no rex on your PATH:"
  echo "  https://www.superlogical.com/rex/docs/installation"
fi
echo "$version installed at $dir/stet"
echo "Try it in a Rex pane:  stet demo"
