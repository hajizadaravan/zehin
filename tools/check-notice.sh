#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

set -eu
cd "$(git rev-parse --show-toplevel)"
notice=$(sed -n '/^  This Source Code Form is subject/,+2s/^  //p' LICENSE)
failed=0
while IFS= read -r -d '' file; do
    header=$(sed -E '1{ /^#!/d; }; s@^(//|#) @@; 4q' "$file")
    if [[ "$header" != "$notice"* ]]; then
        printf 'Missing MPL notice in %s\n' "$file" >&2
        failed=1
    fi
done < <(git ls-files -z -- '*.rs' '*.cpp' '*.h' '*.qml' '*.sh' ':!vendor')
exit "$failed"
