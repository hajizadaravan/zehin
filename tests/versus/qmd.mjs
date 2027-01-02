// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// qmd.mjs : does what `recall.py find qmd-query` does, but keeps the three models of qmd loaded between two
// questions. `qmd query` loads them again for each one, which would take hours here. The answers are the same.
// `qmd.mjs time` measures how long one search takes while the models stay loaded, the way its MCP server does.
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { createStore } from "/home/me/.local/lib/node_modules/@tobilu/qmd/dist/index.js"

const out = "/results/found-qmd-query.json"
const found = existsSync(out) ? JSON.parse(readFileSync(out, "utf8")) : {}
const cases = JSON.parse(readFileSync("/data/questions.json", "utf8"))
// Evenly spread from the start, so that it can be stopped at any time.
const order = [...cases.keys()].sort((a, b) => ((a * 197) % cases.length) - ((b * 197) % cases.length))
const store = await createStore({ dbPath: "/home/me/.cache/qmd/index.sqlite" })
if (process.argv[2] === "time") {
  const step = Math.floor(cases.length / 21), rows = []
  for (let i = 0; i < 21; i++) {
    const start = performance.now(), hits = await store.search({ query: cases[i * step].question, limit: 10 })
    rows.push([Math.round(performance.now() - start), JSON.stringify(hits).length])
  }
  const counted = rows.slice(1), middle = (k) => counted.map((r) => r[k]).sort((a, b) => a - b).slice(9, 11).reduce((a, b) => a + b) / 2
  const result = { ms: middle(0), "slowest ms": Math.max(...counted.map((r) => r[0])), characters: middle(1), asked: counted.length }
  writeFileSync("/results/time-qmd-query-loaded.json", JSON.stringify(result))
  console.log("qmd-query-loaded", result)
  order.length = 0
}
for (const i of order.slice(0, Number(process.argv[2]) || cases.length)) {
  const { id, question } = cases[i]
  if (found[id]) continue
  const hits = await store.search({ query: question, limit: 10 })
  found[id] = [...new Set(hits.map((h) => JSON.stringify(h).match(/\d{4}-\d\d-\d\d [0-9a-f]{6}(?=\.md)/)[0]))]
  writeFileSync(out, JSON.stringify(found, null, 0))
}
await store.close()
