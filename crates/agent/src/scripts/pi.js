// Made by Zehin. Turning Pi off in Zehin deletes this file.
//
// When a session begins, Pi gets the owner's rules, decisions and open work.
// Zehin is told about every step, so it knows who changed a note. When work
// ends without a record of it, Pi is asked for one, once.
import { spawn } from "node:child_process"

const program = "ZEHIN"

// A fault in Zehin never stops Pi.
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
      child = spawn(program, ["hook", "--agent", "pi"], { stdio: ["pipe", "pipe", "ignore"], windowsHide: true })
      child.on("error", end)
      child.on("close", end)
      child.stdin.on("error", () => {})
      child.stdout.setEncoding("utf8").on("data", (part) => (out += part))
      child.stdin.end(JSON.stringify(event))
    } catch { end() }
  })
}

export default function (pi) {
  let page = ""
  let asked = false
  const event = (ctx, name, more) => tell({
    hook_event_name: name,
    session_id: ctx.sessionManager.getSessionId(),
    cwd: ctx.cwd,
    model: ctx.model?.id,
    transcript_path: ctx.sessionManager.getSessionFile(),
    ...more,
  })
  const open = async (ctx, source) => {
    page = (await event(ctx, "SessionStart", { source })).hookSpecificOutput?.additionalContext ?? ""
  }
  const step = (ctx, name, e) => event(ctx, name, { tool_name: e.toolName, tool_use_id: e.toolCallId, tool_input: e.input })
  pi.on("session_start", (e, ctx) => open(ctx, e.reason))
  pi.on("session_compact", (_, ctx) => open(ctx, "compact"))
  pi.on("before_agent_start", (e) => (page ? { systemPrompt: `${e.systemPrompt}\n\n${page}` } : undefined))
  pi.on("tool_call", async (e, ctx) => { await step(ctx, "PreToolUse", e) })
  pi.on("tool_result", async (e, ctx) => { await step(ctx, e.isError ? "PostToolUseFailure" : "PostToolUse", e) })
  pi.on("agent_before_settle", async (e, ctx) => {
    if (e.outcome !== "completed") return
    const r = await event(ctx, "Stop", { stop_hook_active: asked })
    asked = r.decision === "block"
    if (asked) return { entries: [...e.entries, { type: "custom_message", customType: "zehin", content: r.reason, display: true }], continue: true }
  })
  pi.on("session_shutdown", async (_, ctx) => { await event(ctx, "SessionEnd") })
}
