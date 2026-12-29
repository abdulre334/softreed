#!/bin/sh
# Installs SoftReed for the current user, without root. "./install.sh remove" undoes it.
# "./install.sh --add-path" also adds the folder to your PATH, in ~/.zprofile.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
to="${XDG_BIN_HOME:-$HOME/.local/bin}"
mark="# added by the installer of SoftReed"
if [ "${1:-}" = remove ]; then
  rm -f "$to/reed"
  # The versions in reserve and the cache of packages, the only other things that reed keeps.
  data="${XDG_DATA_HOME:-$HOME/.local/share}/softreed"
  cache="${XDG_CACHE_HOME:-$HOME/.cache}/softreed"
  rm -rf "$data/versions" "$cache/packages"
  rmdir "$data" "$cache" 2>/dev/null || true
  if [ -f "$HOME/.zprofile" ] && grep -qF "$mark" "$HOME/.zprofile"; then
    { grep -vF "$mark" "$HOME/.zprofile" || true; } > "$HOME/.zprofile.reed" && cat "$HOME/.zprofile.reed" > "$HOME/.zprofile"
    rm -f "$HOME/.zprofile.reed"
  fi
  echo "Removed SoftReed. Your projects are untouched."
  exit 0
fi
if ! problem=$("$here/reed" version 2>&1 >/dev/null); then
  echo "This program does not start here: $problem"
  echo "It is made for $(cut -d' ' -f3 "$here/releases.txt" | tail -n 1); this computer is $(uname -s) $(uname -m)."
  echo "It needs macOS 11 or newer."
  echo "Otherwise build it: docs/install.html"
  exit 1
fi
# The new program tries itself out, keeps the old one, and puts itself in place, or changes nothing.
"$here/reed" upgrade "$here" "--into=$to"
case ":$PATH:" in
  *":$to:"*) echo "Type: reed version" ;;
  *)
    line="export PATH=\"$to:\$PATH\" $mark"
    if [ "${1:-}" = --add-path ]; then
      grep -qF "$mark" "$HOME/.zprofile" 2>/dev/null || printf '%s\n' "$line" >> "$HOME/.zprofile"
      echo "$to was added to your PATH in ~/.zprofile. Log out and in again, then type: reed version"
    else
      echo "$to is not in your PATH yet. Log out and in again; most systems add it by themselves once it exists."
      echo "If not: ./install.sh --add-path"
    fi ;;
esac
