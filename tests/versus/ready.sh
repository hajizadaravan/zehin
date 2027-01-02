#!/bin/bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# ready.sh : how long each program needs with 108 of the 861 notes until it can answer the first question.
# Uses the programs and models that are installed in the boxes already, in copies of these boxes without their index.
# ready.sh [zehin] [avenox] [qmd] [basic] [palace] : only these. The seconds go into $WORK/results/ready.json by hand.
B=$(cd "$(dirname "$0")" && pwd)/box.sh; cd "${WORK:?}" || exit 1
if [ ! -d data/some ]; then
  (cd data/notes && find . -name '*.md' | sort | awk 'NR % 8 == 1' | cpio -pdm --quiet ../some)
  for b in qmd basic palace; do cp -a --reflink=auto box/$b box/first-$b; mkdir box/first-$b/old; mv box/first-$b/notes box/first-$b/old/; done
  mkdir -p box/first-zehin box/first-avenox
  mv box/first-qmd/.cache/qmd/index.sqlite* box/first-qmd/.config/qmd box/first-qmd/old/
  mv box/first-basic/.basic-memory/{memory.db*,config.json} box/first-basic/old/
  mv box/first-palace/.config/mempalace box/first-palace/old/
  for b in zehin avenox qmd basic palace; do cp -r data/some box/first-$b/notes; done
fi
timed() { # <name> <box> <command>
  local start=$EPOCHREALTIME; $B "$2" bash -c "cd ~/notes; $3" > /dev/null 2>&1 < /dev/null
  echo "$1 $(awk "BEGIN { printf \"%.1f\", $EPOCHREALTIME - $start }") s"
}
$B first-avenox python3 /programs/avenox-346/scripts/install_v3.py --vault /home/me/notes > /dev/null 2>&1
want=${*:-zehin avenox qmd basic palace}
for b in $want; do case $b in
  zehin) timed "Zehin, setup and first search" first-zehin "zehin setup --folder ~/notes --agents claude --apply; zehin find 'What was the first issue I had with my new car after its first service?'" ;;
  avenox) timed "Avenox Beyin" first-avenox "python3 beyin.py sync" ;;
  qmd) timed "qmd" first-qmd "qmd collection add ~/notes --name notes; qmd embed" ;;
  basic) timed "Basic Memory" first-basic "basic-memory project add notes ~/notes --default; basic-memory reindex" ;;
  palace) timed "MemPalace" first-palace "mempalace init ~/notes --yes; mempalace mine ~/notes" ;;
esac; done
