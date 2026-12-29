#!/bin/sh
# Installs SoftReed for the current user, without root. "./install.sh remove" undoes it.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
to="${XDG_BIN_HOME:-$HOME/.local/bin}"
if [ "${1:-}" = remove ]; then
  rm -f "$to/reed"
  # The cache of packages, the only other thing that reed keeps.
  cache="${XDG_CACHE_HOME:-$HOME/.cache}/softreed"
  rm -rf "$cache/packages"
  rmdir "$cache" 2>/dev/null || true
  echo "Removed $to/reed"
  exit 0
fi
if ! "$here/reed" version >/dev/null 2>&1; then
  echo "This program does not start here. It needs a 64-bit Intel or AMD computer and glibc 2.39"
  echo "or newer (Ubuntu 24.04, Debian 13, Fedora 40). Otherwise build it: docs/install.html"
  exit 1
fi
mkdir -p "$to"
# A new file, so that a running reed is not disturbed.
cp "$here/reed" "$to/reed.new"
chmod 755 "$to/reed.new"
mv "$to/reed.new" "$to/reed"
"$to/reed" version
echo "Installed in $to"
case ":$PATH:" in
  *":$to:"*) echo "Type: reed version" ;;
  *) echo "$to is not in your PATH yet. Add this line to ~/.profile and log in again:"
     echo "  export PATH=\"$to:\$PATH\"" ;;
esac
