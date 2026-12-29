import { parseStdin, readAll } from "./lib/run-context.mjs";
import { orchestratorMarker } from "./lib/orchestrator.mjs";
import { recordGuard } from "./lib/guard-log.mjs";
import { lastCall } from "./lib/transcript.mjs";

// UserPromptSubmit hook, and PostToolUse on Bash for a pr-digest run. Past the
// limit below, tells the milestone orchestrator to hand off to a fresh session
// (docs/guidelines/building-a-milestone.md, *Hand-off*), because every further
// wake re-reads its whole context.
//
// Engages only for the milestone orchestrator. Advisory: it never blocks, and the
// note stays short because it is itself re-read on every later call.

const CONTEXT_LIMIT_TOKENS = 250_000;

/** The note for `context` tokens, or "" at or under the limit. */
function note(context) {
  if (context === null || context <= CONTEXT_LIMIT_TOKENS) return "";
  return (
    `Context ${Math.round(context / 1000)}k, over ${CONTEXT_LIMIT_TOKENS / 1000}k. If 100 or more calls ` +
    "remain, hand off (building-a-milestone.md, Hand-off) once no subagent is running: `session-metrics`, " +
    "`/next-prompt` with its block, start the next session with that text, give Mitchell its link, stop."
  );
}

try {
  const payload = parseStdin(await readAll(process.stdin));
  const event = payload?.hook_event_name;
  const digestRun =
    event === "PostToolUse" && payload?.tool_name === "Bash" && /\bpr-digest\b/.test(payload?.tool_input?.command ?? "");
  if ((event === "UserPromptSubmit" || digestRun) && orchestratorMarker(payload)) {
    const text = note(lastCall(payload.transcript_path).context);
    if (text) {
      recordGuard(payload.cwd, "orchestrator-context-limit", "note");
      console.log(JSON.stringify({ hookSpecificOutput: { hookEventName: event, additionalContext: text } }));
    }
  }
} catch {
  // No transcript, unreadable stdin: the hand-off is advice, never a failure.
}
process.exit(0);
