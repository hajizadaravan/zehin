// Made by Zehin. Turning OpenCode off in Zehin deletes this file.
//
// When a session begins, OpenCode gets the owner's rules, decisions and open
// work. Zehin is told about every step, so it knows who changed a note. When
// work ends without a record of it, OpenCode is asked for one, once.
import { spawn } from "node:child_process"

const program = "ZEHIN"

// A fault in Zehin never stops OpenCode.
function tell(event) {
  return new Promise((done) => {
    let out = ""
    let child
    const end = () => {
      clearTimeout(late)
      try { done(JSON.parse(out)) } catch { done({}) }
    }
    const late = setTimeout(() => child?.kill(), 15000)
    try {
      child = spawn(program, ["hook", "--agent", "opencode"], { stdio: ["pipe", "pipe", "ignore"], windowsHide: true })
      child.on("error", end)
      child.on("close", end)
      child.stdin.on("error", () => {})
      child.stdout.setEncoding("utf8").on("data", (part) => (out += part))
      child.stdin.end(JSON.stringify(event))
    } catch { end() }
  })
}

// `find` tells where a session works and which one it belongs to.
function bridge(find, fallback) {
  const known = new Map()
  const session = (id) => {
    if (!known.has(id)) known.set(id, find(id).catch(() => ({})).then(async (info) => {
      if (info.parent) return { ...(await session(info.parent)), child: true }
      return { id, cwd: info.cwd || fallback }
    }))
    return known.get(id)
  }
  const event = (s, name, more) => tell({ hook_event_name: name, session_id: s.id, cwd: s.cwd, model: s.model, ...more })
  const open = (s, source) => event(s, "SessionStart", { source }).then((r) => r.hookSpecificOutput?.additionalContext ?? "")
  return {
    async page(id, model) {
      const s = await session(id)
      if (s.child) return ""
      s.model = model
      return (s.page ??= open(s, "startup"))
    },
    async compacted(id) {
      const s = known.has(id) && (await session(id))
      if (s?.page) s.page = open(s, "compact")
    },
    async step(name, id, tool, call, input) {
      await event(await session(id), name, { tool_name: tool, tool_use_id: call, tool_input: input })
    },
    async stopped(id, ask) {
      const s = known.has(id) && (await session(id))
      if (!s?.page) return
      const r = await event(s, "Stop")
      if (r.decision === "block") await ask(r.reason)
    },
  }
}

export default {
  id: "zehin",
  async setup(ctx) {
    const zehin = bridge(async (sessionID) => {
      const s = await ctx.session.get({ sessionID })
      return { parent: s.parentID, cwd: s.location?.directory }
    }, ctx.location.directory)
    await ctx.session.hook("context", async (e) => {
      const text = await zehin.page(e.sessionID, e.model.id)
      if (text) e.system.push({ type: "text", text })
    })
    await ctx.tool.hook("execute.before", (e) => zehin.step("PreToolUse", e.sessionID, e.tool, e.id, e.input))
    await ctx.tool.hook("execute.after", (e) =>
      zehin.step(e.status === "error" ? "PostToolUseFailure" : "PostToolUse", e.sessionID, e.tool, e.id, e.input))
    const end = new AbortController()
    void (async () => {
      for await (const e of ctx.event.subscribe({ signal: end.signal })) {
        const sessionID = e.data?.sessionID
        if (e.type === "session.compaction.ended") void zehin.compacted(sessionID)
        if (e.type === "session.execution.succeeded") void zehin.stopped(sessionID, (text) => ctx.session.synthetic({ sessionID, text }))
      }
    })().catch(() => {})
    return () => end.abort()
  },
  // OpenCode 1
  async server({ client, directory }) {
    const chosen = new Map()
    const zehin = bridge(async (id) => {
      const { data } = await client.session.get({ path: { id } })
      return { parent: data?.parentID, cwd: data?.directory }
    }, directory)
    return {
      "chat.message": async ({ sessionID, agent, model }) => { chosen.set(sessionID, { agent, model }) },
      "experimental.chat.system.transform": async ({ sessionID, model }, out) => {
        const text = sessionID && (await zehin.page(sessionID, model?.id))
        if (text) out.system.push(text)
      },
      "tool.execute.before": (e, { args }) => zehin.step("PreToolUse", e.sessionID, e.tool, e.callID, args),
      "tool.execute.after": (e) => zehin.step("PostToolUse", e.sessionID, e.tool, e.callID, e.args),
      event: async ({ event }) => {
        const id = event.properties?.sessionID
        if (event.type === "session.compacted") await zehin.compacted(id)
        if (event.type === "session.idle") await zehin.stopped(id, (text) =>
          client.session.promptAsync({ path: { id }, body: { ...chosen.get(id), parts: [{ type: "text", text, synthetic: true }] } }))
      },
    }
  },
}
