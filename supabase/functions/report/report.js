// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Takes an error report and keeps it for 180 days. Anything that does not look
// like a report of app/reports.cpp is refused, so no other text gets in here.
// The address of the sender is neither read nor stored.

const longest = 8000;
// Enough for an alpha, and too little to fill the database on purpose.
const perDay = 500;

const head = [
  /^Zehin (\d{1,4}(?:\.\d{1,6}){3}(?:-alpha|-beta)?)$/,
  /^Error: ([A-Z]{2,10}|0x[0-9a-f]{8}|PANIC at [A-Za-z0-9_./+-]{1,160}:\d{1,7})$/,
  /^System: [A-Za-z0-9 ,._()+-]{1,200}$/,
  /^Screen: [A-Za-z0-9 ,._()+-]{1,200}$/,
  /^Qt: [A-Za-z0-9 ._()+-]{1,60}$/,
];
const place = /^[A-Za-z0-9_.+-]{1,80}\+[0-9a-f]{1,16}$/;

export function read(text) {
  const lines = text.replace(/\n$/, "").split("\n");
  if (lines.length < head.length || lines.length > 80) return null;
  const found = head.map((rule, i) => rule.exec(lines[i]));
  const places = lines.slice(head.length);
  if (found.includes(null) || !places.every((line) => place.test(line))) return null;
  return { version: found[0][1], error: found[1][1], places, body: text };
}

async function problem({ version, error, places }) {
  // A panic says where it is. Otherwise the places inside Zehin count, and the names of
  // the libraries in between: their insides differ from one system to the next.
  const own = (line) => line.startsWith("zehin+");
  const where = error.startsWith("PANIC") ? [] : [
    ...places.slice(0, 4).map((line) => own(line) ? line : line.replace(/\+[^+]*$/, "")),
    ...places.filter(own).slice(0, 3),
  ];
  const bytes = new TextEncoder().encode([version, error, ...where].join("\n"));
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  return Array.from(hash.slice(0, 6), (b) => b.toString(16).padStart(2, "0")).join("");
}

async function limited(request) {
  if (Number(request.headers.get("content-length") ?? 0) > longest) return null;
  const decoder = new TextDecoder("utf-8", { fatal: true });
  let text = "", size = 0;
  try {
    for await (const chunk of request.body ?? []) {
      size += chunk.length;
      if (size > longest) return null;
      text += decoder.decode(chunk, { stream: true });
    }
    return text + decoder.decode();
  } catch {
    return null;
  }
}

const answer = (status) => new Response(null, { status, headers: { "cache-control": "no-store" } });

// `query` runs one statement with its parameters and returns the rows.
export async function handle(request, query) {
  const expire = () => query("delete from reports where received_on < current_date - 180", []);
  // A free database goes to sleep without visits, and old reports have to go even if no new one comes.
  if (request.method === "GET" && new URL(request.url).pathname.endsWith("/awake")) {
    await expire();
    return answer(204);
  }
  if (request.method !== "POST") return answer(405);
  const text = await limited(request);
  const report = text === null ? null : read(text);
  if (!report) return answer(400);
  await expire();
  const kept = await query(
    `insert into reports (problem, version, error, body)
     select $1::text, $2::text, $3::text, $4::text
     where (select count(*) from reports where received_on = current_date) < $5::int returning id`,
    [await problem(report), report.version, report.error, report.body, perDay],
  );
  return answer(kept.length ? 204 : 429);
}
