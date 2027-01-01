#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Puts function names next to the places in an error report.

    tools/read-report.py build/app/zehin < report.txt     Linux, before it is stripped
    tools/read-report.py build/zehin.map < report.txt     Windows

The file has to come from the same build as the copy that crashed.
"""
import bisect
import re
import shutil
import subprocess
import sys


def windows(path):
    """Addresses and names from the map that the Microsoft linker writes."""
    text = open(path, encoding="utf-8", errors="replace").read()
    base = int(re.search(r"Preferred load address is ([0-9a-fA-F]+)", text)[1], 16)
    found = re.findall(r"^ [0-9a-f]{4}:[0-9a-f]{8} +(\S+) +([0-9a-f]{16}) ", text, re.M)
    rows = sorted((int(address, 16) - base, name) for name, address in found if int(address, 16) >= base)
    starts = [start for start, _ in rows]

    def name(offset):
        at = bisect.bisect_right(starts, offset) - 1
        return rows[at][1] if at >= 0 else "?"

    return name


def linux(path):
    def name(offset):
        lines = subprocess.run(["addr2line", "-f", "-e", path, hex(offset)], capture_output=True, text=True, check=True)
        return lines.stdout.splitlines()[0]

    return name


def readable(name):
    for tool in ("llvm-undname",) if name.startswith("?") else ("c++filt", "llvm-cxxfilt"):
        if shutil.which(tool):
            lines = subprocess.run([tool, name], capture_output=True, text=True).stdout.split("\n")
            return next((line for line in reversed(lines) if line.strip()), name)
    return name


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    find = (windows if sys.argv[1].endswith(".map") else linux)(sys.argv[1])
    first = True
    for line in sys.stdin.read().splitlines():
        place = re.fullmatch(r"(.+)\+([0-9a-f]+)", line)
        if place and place[1] == "zehin":
            # The first place is where it stopped. The others are where a call returns to.
            line = f"{line:<20} {readable(find(int(place[2], 16) - (not first)))}"
        first = first and not place
        print(line)


main()
