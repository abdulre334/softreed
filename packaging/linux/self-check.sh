#!/bin/sh
# Tries SoftReed on this computer: commands, files, HTTPS, a server, a database and Chrome.
# It writes only below this folder, starts reed and Chrome, and asks example.com and badssl.com once each.
cd "$(dirname "$0")" || exit 1
rm -rf self-check-files
SELF_CHECK_FOLDER="$PWD/self-check-files" "${REED:-./reed}" run --allow-read --allow-write=. --allow-env --allow-run --allow-net --allow-serve self-check/check.reed
code=$?
echo "The result is in self-check.txt. It has no names, keys or settings in it."
exit $code
