#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Sign a finished release file on the maintainer's machine.
set -euo pipefail
version=$1
file=$2
name=$(basename "$file")
key=$ZEHIN_SIGNING_KEY
public=$(dirname "$0")/../packaging/zehin.pub
[[ $version =~ ^[0-9]+(\.[0-9]+){3}(-alpha|-beta)?$ && -s $file ]]
case "$name" in
    zehin-linux-x86_64) [[ $("$file" --version) == "zehin $version" ]] ;;
    zehin-windows-x86_64.exe)
        python3 - "$file" "$version" <<'PYTHON'
import pefile
import sys

image = pefile.PE(sys.argv[1])
versions = [table.entries for block in image.FileInfo for item in block
            if item.Key == b"StringFileInfo" for table in item.StringTable]
# Inno Setup pads these values with spaces.
if not versions or any(v.get(b"ProductVersion", b"").strip() != sys.argv[2].encode()
                       or v.get(b"ProductName", b"").strip() != b"Zehin" for v in versions):
    sys.exit("The Windows installer does not match the requested Zehin version")
PYTHON
        ;;
    *) exit 2 ;;
esac
openssl pkey -in "$key" -pubout | cmp - "$public"
message=$(mktemp)
trap 'rm -f "$message"' EXIT
printf '%s\n%s\n%s\n' "$name" "$version" "$(sha256sum < "$file" | cut -d' ' -f1)" > "$message"
openssl pkeyutl -sign -rawin -inkey "$key" -in "$message" -out "$file.sig"
openssl pkeyutl -verify -rawin -pubin -inkey "$public" -in "$message" -sigfile "$file.sig"
