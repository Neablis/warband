// PreToolUse hook (matcher: Bash). One ask and two refusals.
//
//   gh pr create   without --draft                                 -> ask
//   gh pr create   without --draft, from a milestone part's branch -> deny
//   gh pr create|edit  with a model id in the title or body        -> deny
//
// A PR opened ready pays a CI run on every push. The head branch is
// `--head`/`-H` when given, else the branch checked out at the payload's cwd.
// It asks rather than denies on ordinary branches because there are good reasons
// to open one ready: a prose fix, a revert, a PR Mitchell wants now.
// `gh pr ready` passes: it is what starts the one full CI run.
//
// Fails open: any parse problem or missing git exits 0.

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { parseShell } from "./lib/shell.mjs";
import { currentBranch, isPartBranch } from "./lib/part-branch.mjs";
import { findModelId } from "./lib/model-id.mjs";

let input = "";
process.stdin.setEncoding("utf8");
for await (const chunk of process.stdin) input += chunk;

let parsed;
try {
  parsed = JSON.parse(input || "{}");
} catch {
  process.exit(0);
}

const command = String(parsed?.tool_input?.command ?? "");
if (!command) process.exit(0);
const cwd = typeof parsed?.cwd === "string" && parsed.cwd ? parsed.cwd : process.cwd();

// `gh` must be the COMMAND WORD of a segment, not merely a substring. EOF)"` arrives as one word.
function ghCalls(command) {
  const calls = [];
  for (const seg of parseShell(command)) {
    if (seg.words[0]?.split("/").pop() !== "gh") continue;
    const pr = seg.words.indexOf("pr");
    if (pr === -1) continue;
    calls.push({ sub: seg.words[pr + 1] ?? "", args: seg.words.slice(pr + 2), heredocs: seg.heredocs });
  }
  return calls;
}

/** The values of `names` in `args`, in both `--x v` and `--x=v` spellings. */
function optionValues(args, names) {
  const out = [];
  for (let i = 0; i < args.length; i += 1) {
    const a = args[i];
    if (names.includes(a)) out.push(args[(i += 1)] ?? "");
    else {
      const eq = names.find((n) => n.startsWith("--") && a.startsWith(`${n}=`));
      if (eq) out.push(a.slice(eq.length + 1));
    }
  }
  return out;
}

// `--draft=false` is gh's boolean flag set off: the PR opens ready.
const DRAFT = new Set(["--draft", "-d", "--draft=true", "--draft=1"]);
const hasDraft = (args) => args.some((a) => DRAFT.has(a));

function respond(permissionDecision, reason) {
  console.log(
    JSON.stringify({
      hookSpecificOutput: {
        hookEventName: "PreToolUse",
        permissionDecision,
        permissionDecisionReason: reason,
      },
    }),
  );
  process.exit(0);
}
const ask = (reason) => respond("ask", reason);

const calls = ghCalls(command);

for (const call of calls.filter((c) => c.sub === "create" || c.sub === "edit")) {
  const texts = [
    ...optionValues(call.args, ["--title", "-t", "--body", "-b"]),
    ...optionValues(call.args, ["--body-file", "-F"]).map((f) => {
      if (f === "-") return call.heredocs.join("\n");
      try {
        return readFileSync(resolve(cwd, f), "utf8");
      } catch {
        return ""; // an unreadable body file is gh's error to report
      }
    }),
  ];
  const found = texts.map(findModelId).find(Boolean);
  if (found) {
    respond(
      "deny",
      `The PR title or body contains a model id ("${found}"). Remove it; the body ends ` +
        "with the Claude Code attribution line and the session link, nothing more.",
    );
  }
}

const creates = calls.filter((c) => c.sub === "create");
const headOf = (call) => optionValues(call.args, ["--head", "-H"]).pop() ?? currentBranch(cwd);
const onPart = creates.filter((c) => isPartBranch(headOf(c)));

if (onPart.some((c) => !hasDraft(c.args))) {
  respond(
    "deny",
    "This is a milestone part's branch: open it as a draft (build-a-part), on the part " +
      "below it or main for part 1. Add --draft. Only the top part of the stack is marked " +
      "ready, for the milestone's one full CI run (close-a-milestone step 1).",
  );
}

if (creates.some((c) => !hasDraft(c.args))) {
  ask(
    "This opens a PR ready rather than as a draft. AGENTS.md: \"open that PR as a " +
      "draft, and mark it ready only when you believe it is green.\" A ready PR pays a " +
      "CI run on every push, from an account-wide monthly budget. Add --draft, then " +
      "`gh pr ready <n>`: CI on the PR runs the full suite. " +
      "Override deliberately for a prose fix, a revert, or a PR asked for right now.",
  );
}

process.exit(0);
