#!/bin/bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# box.sh [-n] <name> <command...>
# Runs a command in a closed box. Its home is $WORK/box/<name>; nothing of the
# real home is in there. There is no network, except with -n.
here=$(cd "$(dirname "$0")" && pwd)
: "${WORK:?set WORK to an empty folder for programs, notes and results}"
net=--unshare-net
[ "$1" = -n ] && { net=; shift; }
home=$WORK/box/$1; shift
mkdir -p "$home" "$WORK/data" "$WORK/bin" "$WORK/results"
node=$(dirname "$(dirname "$(readlink -f "$(command -v node)")")")
exec bwrap --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
  --ro-bind /etc /etc --ro-bind /sys /sys --ro-bind-try /run/systemd/resolve /run/systemd/resolve \
  --proc /proc --dev-bind /dev /dev --tmpfs /tmp --bind "$home" /home/me \
  --ro-bind "$here" /versus --ro-bind "$WORK/data" /data --ro-bind "$WORK/bin" /programs --bind "$WORK/results" /results --ro-bind "$node" /node \
  --clearenv --setenv FLAGS "$FLAGS" --setenv ROUND "$ROUND" --setenv N "$N" --setenv QFLAGS "$QFLAGS" --setenv WAIT "${WAIT:-7}" --setenv NOTE "${NOTE:-Long note.md}" --setenv HOME /home/me --setenv USER me --setenv LANG C.UTF-8 \
  --setenv PYTHONDONTWRITEBYTECODE 1 --setenv DO_NOT_TRACK 1 \
  --setenv PATH /home/me/.local/bin:/programs:/node/bin:/usr/bin \
  --chdir /home/me --die-with-parent --unshare-pid $net "$@"
