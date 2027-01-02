#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""notes.py <longmemeval_oracle.json> <folder> <questions.json>

Turns the conversations of LongMemEval into a folder of Markdown notes, one
note for each conversation, and writes down which notes answer which question.
The names of the notes say nothing about what is in them. LongMemEval has some
conversations several times under different names: here they are one note."""
import datetime, hashlib, json, pathlib, sys

source, folder, questions = sys.argv[1], pathlib.Path(sys.argv[2]), sys.argv[3]
names, same, asked = {}, {}, []
for q in json.load(open(source)):
    for key, when, turns in zip(q["haystack_session_ids"], q["haystack_dates"], q["haystack_sessions"]):
        if key in names:
            continue
        words = "\n".join(f"{t['role']}: {t['content'].strip()}" for t in turns)
        if words in same:
            names[key] = same[words]
            continue
        day = datetime.datetime.strptime(when.split(" (")[0], "%Y/%m/%d")
        name = f"{day:%Y}/{day:%Y-%m-%d} {hashlib.sha256(words.encode()).hexdigest()[:6]}.md"
        names[key] = same[words] = name
        text = f"# Conversation on {day.day} {day:%B %Y}\n"
        for t in turns:
            text += f"\n**{'Me' if t['role'] == 'user' else 'Assistant'}:** {t['content'].strip()}\n"
        at = folder / name
        at.parent.mkdir(parents=True, exist_ok=True)
        at.write_text(text)
    # Questions that end in _abs have no answer in the notes.
    if not q["question_id"].endswith("_abs"):
        asked.append({"id": q["question_id"], "kind": q["question_type"], "question": q["question"],
                      "notes": sorted({names[k] for k in q["answer_session_ids"]})})
json.dump(asked, open(questions, "w"), indent=1)
print(len(same), "notes,", len(asked), "questions,", sum(f.stat().st_size for f in folder.rglob("*.md")), "bytes")
