// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import postgres from "npm:postgres@3.4.7";
import { handle } from "./report.js";

const sql = postgres(Deno.env.get("SUPABASE_DB_URL")!, { max: 2, idle_timeout: 20, prepare: false });
const query = (text: string, parameters: unknown[]) => sql.unsafe(text, parameters as never[]);

Deno.serve((request) =>
  handle(request, query).catch((error) => {
    console.error(error.message);
    return new Response(null, { status: 500 });
  })
);
