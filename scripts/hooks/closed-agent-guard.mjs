import { join } from "node:path";
import { parseStdin, readAll } from "./lib/run-context.mjs";
import { orchestratorMarker } from "./lib/orchestrator.mjs";
import { recordGuard } from "./lib/guard-log.mjs";
import { lastCall } from "./lib/transcript.mjs";

// PreToolUse hook (matcher: SendMessage). A subagent that has reported is closed:
// a follow-up goes to a new agent with a brief. Resuming an old one re-writes and
// then carries everything it ever read.
//
// Engages only for the milestone orchestrator (lib/orchestrator.mjs). It reads
// the target's own transcript and denies the message when either holds:
//   - its last record is older than IDLE_LIMIT_SECONDS;
//   - its last call carried more than CONTEXT_LIMIT_TOKENS.
//
// What still passes is an answer to an agent that is running and blocked on you.
// Exit 2 blocks; an unknown name or unreadable transcript exits 0.

const IDLE_LIMIT_SECONDS = 270;

// A fresh agent with a brief starts near 40k; 150k is where carrying the old context costs more
// than a new brief does.
const CONTEXT_LIMIT_TOKENS = 150_000;

try {
  const payload = parseStdin(await readAll(process.stdin));
  if (!orchestratorMarker(payload)) process.exit(0);

  const to = payload?.tool_input?.to;
  const session = payload.transcript_path;
  // An agent id is one path segment; anything else is a name, or not ours to open.
  if (typeof to !== "string" || !/^[A-Za-z0-9_-]+$/.test(to)) process.exit(0);
  if (typeof session !== "string" || !session.endsWith(".jsonl")) process.exit(0);

  let last;
  try {
    last = lastCall(join(session.slice(0, -".jsonl".length), "subagents", `agent-${to.replace(/^agent-/, "")}.jsonl`));
  } catch {
    process.exit(0); // a name, or an agent with no transcript yet
  }
  const { lastAt, context } = last;

  const idleSeconds = lastAt === null ? null : (Date.now() - lastAt) / 1000;
  const idle = idleSeconds !== null && idleSeconds > IDLE_LIMIT_SECONDS;
  const deep = context !== null && context > CONTEXT_LIMIT_TOKENS;
  if (!idle && !deep) process.exit(0);

  const minutes = idleSeconds === null ? "unknown" : `${(idleSeconds / 60).toFixed(1)} min`;
  const size = context === null ? "unknown" : `${Math.round(context / 1000)}k tokens`;
  const why = [
    idle && `its prompt cache has expired (limit ${IDLE_LIMIT_SECONDS}s), so the next call re-writes its whole context`,
    deep && `every call after this message would re-read that context (limit ${CONTEXT_LIMIT_TOKENS / 1000}k)`,
  ].filter(Boolean);
  recordGuard(payload.cwd, "closed-agent-guard", "deny");
  console.error(
    `Agent ${to} is closed to follow-ups: idle ${minutes}, context at its last call ${size}. ` +
      `${why.join("; ")}. Dispatch a NEW agent of the same type with a brief instead: ` +
      "the branch, its head sha, the findings or asks verbatim, the files, and what done means.",
  );
  process.exit(2);
} catch {
  process.exit(0);
}
