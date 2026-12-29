import { parseStdin, readAll } from "./lib/run-context.mjs";
import { parseShell } from "./lib/shell.mjs";
import { orchestratorMarker } from "./lib/orchestrator.mjs";
import { recordGuard } from "./lib/guard-log.mjs";

// PreToolUse hook (matchers: get_job_logs, and Bash for `gh`). A CI log is read
// once, by an agent that ends; only its conclusion belongs in the orchestrator's
// context. Denied, for the milestone orchestrator only:
//   - the `get_job_logs` MCP tool;
//   - `gh run view ... --log` or `--log-failed`.
//
// `gh run view <id>` without a log flag passes. Exit 2 blocks; anything it cannot
// work out exits 0.

const LOG_FLAG = /^--log(?:-failed)?(?:=.*)?$/;

try {
  const payload = parseStdin(await readAll(process.stdin));
  if (!orchestratorMarker(payload)) process.exit(0);

  const tool = String(payload.tool_name ?? "");
  let what = "";
  if (/(?:^|__)get_job_logs$/.test(tool)) {
    what = "get_job_logs";
  } else if (tool === "Bash") {
    const reads = parseShell(String(payload.tool_input?.command ?? "")).some((seg) => {
      if (seg.words[0]?.split("/").pop() !== "gh") return false;
      const run = seg.words.indexOf("run");
      return run !== -1 && seg.words[run + 1] === "view" && seg.words.slice(run + 2).some((w) => LOG_FLAG.test(w));
    });
    if (reads) what = "`gh run view --log`";
  }
  if (!what) process.exit(0);

  recordGuard(payload.cwd, "orchestrator-lean-reads", "deny");
  console.error(
    `The orchestrator does not read CI logs (${what}): its context is re-read on every wake. ` +
      "Send the failing run to a subagent with the `ci-triage` skill and ask for the root cause " +
      "in under 200 words. Read check state with one `pull_request_read get_check_runs` call.",
  );
  process.exit(2);
} catch {
  process.exit(0);
}
