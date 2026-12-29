import { parseStdin, readAll } from "./lib/run-context.mjs";
import { recordGuard } from "./lib/guard-log.mjs";

// SubagentStop hook (matcher: part-reviewer). The full review goes to a file and
// only its outline comes back, so the review's text never sits in the
// orchestrator's context. Blocks the stop once when the final message is longer
// than MAX_CHARS or has no `Full review:` line with a path; `stop_hook_active`
// lets the retry through so this can never loop.

// About 1k tokens, the size Fix 3 asks a reviewer's hand-back to stay under.
const MAX_CHARS = 4000;

const payload = parseStdin(await readAll(process.stdin));
if (!payload || payload.stop_hook_active) process.exit(0);
if (payload.agent_type !== "part-reviewer") process.exit(0);

const text = String(payload.last_assistant_message ?? "");
if (!text.trim()) process.exit(0);
// A reviewer that could not review has no review to file.
if (/Exit:\s*\**\s*(?:BLOCKED|DESCOPED)\b/.test(text)) process.exit(0);

// `[ \t]`, not `\s`: see implementer-report-check.mjs.
const filed = /^[ \t#>*-]*full review\**:\**[ \t]*`?[^\s`]*[/.][^\s`]*/im.test(text);
const long = text.length > MAX_CHARS;

if (long || !filed) {
  const missing = [
    long && `the hand-back is ${text.length} characters (limit ${MAX_CHARS})`,
    !filed && "no `Full review:` line with the file's path",
  ].filter(Boolean);
  recordGuard(payload.cwd, "reviewer-report-check", "deny");
  console.error(
    "finish: write the full review to a file and hand back only its outline. " +
      `Now: ${missing.join("; ")}. ` +
      'Write it to "$(git rev-parse --git-common-dir)/warband-reviews/pr-<n>-<short sha>.md" with a shell ' +
      "heredoc (`mkdir -p` the directory first), then hand back only: the verdict; one line per finding " +
      "(severity, file:line, six words); and a `Full review:` line with that path.",
  );
  process.exit(2);
}
process.exit(0);
