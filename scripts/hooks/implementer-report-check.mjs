import { join } from "node:path";
import { parseStdin, readAll } from "./lib/run-context.mjs";
import { handbacks } from "./lib/transcript.mjs";

// SubagentStop hook (matcher: phase-implementer). The orchestrator never reads
// code, so this report is all it sees. Three things are not optional: the pushed
// sha, the red-first table (the edit that broke each test, and the failure text)
// and a `Closed:` line. It is also at most 3,000 characters, because the
// orchestrator pays to read it again on every later call. Missing any, or over,
// the stop is blocked once; `stop_hook_active` lets the retry through so this
// can never loop.
//
// A report that declares `Exit: BLOCKED` or `Exit: DESCOPED` may have nothing to
// push, so only its length is checked.
//
// In auto mode the report is a `SubagentHandback` call, and
// `last_assistant_message` holds only the closing text. At the stop it is read
// from the subagent's transcript, which is after the caller has it. Registered
// as PreToolUse on `SubagentHandback`, this refuses the call before delivery,
// once: the harness drops a report it has refused too often.

const payload = parseStdin(await readAll(process.stdin));
if (!payload || payload.stop_hook_active) process.exit(0);
if (payload.agent_type !== "phase-implementer") process.exit(0);

/** The report to check, or "" when there is none or it cannot be read. */
function report() {
  try {
    if (payload.hook_event_name === "PreToolUse") {
      if (payload.tool_name !== "SubagentHandback") return "";
      const file = join(
        payload.transcript_path.replace(/\.jsonl$/, ""),
        "subagents",
        `agent-${payload.agent_id}.jsonl`,
      );
      // An earlier call means this one is the retry.
      if (handbacks(file).some((call) => call.id !== payload.tool_use_id)) return "";
      return String(payload.tool_input?.message ?? "");
    }
    const delivered = payload.agent_transcript_path && handbacks(payload.agent_transcript_path).at(-1);
    return delivered ? delivered.message : String(payload.last_assistant_message ?? "");
  } catch {
    return "";
  }
}

const text = report();
if (!text.trim()) process.exit(0);
const MAX = 3000;
const length = [...text].length;
const tooLong = length > MAX && `This report is ${length} characters, over 3,000 characters allowed: cut it.`;
const exited = /Exit:\s*\**\s*(?:BLOCKED|DESCOPED)\b/.test(text);

const sha = /\b[0-9a-f]{40}\b/.test(text) || /pushed\b[^\n]{0,120}?\b[0-9a-f]{7,40}\b/i.test(text);
// `[ \t]`, not `\s`, and no separate `\**`: either one let the prefix be
// matched many ways, and a report of blank lines took seconds.
const redFirst = /^[ \t#>*-]*red[ -]first\b/im.test(text);
const closed = /^[ \t#>*-]*closed\**:/im.test(text);

const problems = [];
if (!exited && (!sha || !redFirst || !closed)) {
  const missing = [!sha && "the pushed sha", !redFirst && "a Red first table", !closed && "a `Closed:` line"].filter(
    Boolean,
  );
  problems.push(
    "finish: report the pushed sha and the red-first table (edit → failure text), and " +
      "a `Closed:` line: this agent takes no follow-ups; a new agent takes any fix. " +
      `Missing: ${missing.join(", ")}.`,
  );
}
if (tooLong) problems.push(tooLong);
if (problems.length > 0) {
  console.error(problems.join("\n"));
  process.exit(2);
}
process.exit(0);
