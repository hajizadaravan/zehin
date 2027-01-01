// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// node --test tests/server
import assert from "node:assert/strict";
import { test } from "node:test";
import { handle, read } from "../../supabase/functions/report/report.js";

const sample = [
  "Zehin 0.1.2701.72-alpha",
  "Error: SIGSEGV",
  "System: Arch Linux, 7.3, x86_64",
  "Screen: wayland, Hyprland, scale 1.5, OpenGL",
  "Qt: 6.12.1",
  "libc.so.6+3e5d0",
  "zehin+1a2b3c",
  "zehin+22",
  "",
].join("\n");

const post = (body, headers = {}) =>
  new Request("https://example.test/report", { method: "POST", body, headers });

// Remembers what would reach the database.
function desk(full = false) {
  const asked = [];
  const query = async (text, parameters) => {
    asked.push({ text, parameters });
    return text.startsWith("insert") && !full ? [{ id: 1 }] : [];
  };
  return { asked, send: async (request) => (await handle(request, query)).status };
}

test("a report is kept as it came", async () => {
  const { asked, send } = desk();
  assert.equal(await send(post(sample)), 204);
  const [, version, error, body] = asked.at(-1).parameters;
  assert.deepEqual([version, error, body], ["0.1.2701.72-alpha", "SIGSEGV", sample]);
  assert.match(asked[0].text, /^delete .* current_date - 180$/);
});

test("the same place is the same problem", async () => {
  const problem = async (text) => {
    const { asked, send } = desk();
    assert.equal(await send(post(text)), 204);
    return asked.at(-1).parameters[0];
  };
  const first = await problem(sample);
  assert.match(first, /^[0-9a-f]{12}$/);
  // Another build of a system library is the same problem, another place in Zehin is not.
  assert.equal(await problem(sample.replace("libc.so.6+3e5d0", "libc.so.6+99")), first);
  assert.notEqual(await problem(sample.replace("libc.so.6", "libQt6Quick.so.6")), first);
  assert.notEqual(await problem(sample.replace("1a2b3c", "1a2b3d")), first);
  assert.notEqual(await problem(sample.replace(".72-", ".73-")), first);
  const panic = sample.replace("SIGSEGV", "PANIC at crates/core/src/note.rs:120");
  assert.equal(await problem(panic.replace("1a2b3c", "77")), await problem(panic));
});

test("nothing but a report gets in", async () => {
  for (const text of [
    "",
    "hello",
    sample + "My diary\n",
    sample + "/home/someone/Diary.md+12\n",
    sample.replace("SIGSEGV", "SIGSEGV my text"),
    sample.replace("Arch Linux", "<script>"),
    sample.replace("Qt: 6.12.1\n", ""),
    sample + "zehin+1\n".repeat(200),
    sample + "x".repeat(9000),
    new Uint8Array([0xff, 0xfe]),
  ]) {
    const { asked, send } = desk();
    assert.equal(await send(post(text)), 400);
    assert.equal(asked.length, 0);
  }
  assert.equal(read(sample).places.length, 3);
});

test("a long body is not read to the end", async () => {
  let pulled = 0;
  const body = new ReadableStream({
    pull(controller) {
      pulled += 1;
      controller.enqueue(new Uint8Array(1000).fill(65));
    },
  });
  const { send } = desk();
  const request = new Request("https://example.test/report", { method: "POST", body, duplex: "half" });
  assert.equal(await send(request), 400);
  assert.ok(pulled < 20);
});

test("only the app's own calls are answered", async () => {
  const { asked, send } = desk();
  assert.equal(await send(new Request("https://example.test/report")), 405);
  assert.equal(asked.length, 0);
  assert.equal(await send(new Request("https://example.test/functions/v1/report/awake")), 204);
  assert.equal(asked.length, 1);
  assert.equal(await desk(true).send(post(sample)), 429);
});
