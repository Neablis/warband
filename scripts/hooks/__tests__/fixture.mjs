import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HOOKS_DIR = join(dirname(fileURLToPath(import.meta.url)), "..");

// A real git repo, because the hooks ask git where they are. realpathSync because
// macOS resolves /var to /private/var, and the hooks compare resolved paths.
export function makeRepo() {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "wb-repo-")));
  execFileSync("git", ["init", "-q"], { cwd: root });
  return root;
}

export function makeLooseDir() {
  return realpathSync(mkdtempSync(join(tmpdir(), "wb-nogit-")));
}

/** A linked worktree of `root`, with one commit so `git worktree add` has something to check out. */
export function makeLinkedWorktree(root) {
  writeFileSync(join(root, "README.md"), "root\n");
  execFileSync("git", ["add", "README.md"], { cwd: root });
  execFileSync(
    "git",
    ["-c", "user.email=test@example.com", "-c", "user.name=Test", "commit", "-q", "-m", "init"],
    { cwd: root },
  );
  const linked = join(realpathSync(mkdtempSync(join(tmpdir(), "wb-worktree-"))), "linked");
  execFileSync("git", ["worktree", "add", "-q", linked], { cwd: root });
  return linked;
}

// `options.cwd` matters for hooks that shell out to git from their own working
// directory rather than from a path in the payload — check-destructive-git.mjs
// counts worktrees that way, so its tests must be able to point it at a
// purpose-built repo instead of whatever repo the test runner happens to be in.
export function runHook(name, payload, options = {}) {
  return runHookRaw(name, JSON.stringify(payload), options);
}

// For tests that need to send stdin a hook's own `parseStdin` cannot parse.
// `runHook` always JSON.stringifies its payload, so it can never produce
// genuinely malformed input — this sends `rawInput` through untouched.
export function runHookRaw(name, rawInput, options = {}) {
  const res = spawnSync(process.execPath, [join(HOOKS_DIR, name)], {
    input: rawInput,
    encoding: "utf8",
    cwd: options.cwd,
    // A hook that hangs (e.g. a backtracking regex) is killed and returns
    // status null with `signal` set, instead of stalling the suite.
    timeout: options.timeout,
  });
  let json = null;
  try {
    json = res.stdout.trim() ? JSON.parse(res.stdout) : null;
  } catch {
    json = null;
  }
  return { status: res.status, signal: res.signal, stdout: res.stdout, stderr: res.stderr, json };
}

export function decision(res) {
  // A non-zero exit with no parseable JSON on stdout produces the SAME
  // `null` as a successful allow — which is also the expected value in
  // every allow-path test in this suite. Without this check, a hook that
  // crashed instead of allowing would pass those tests silently.
  if (res.status !== 0) {
    throw new Error(`hook exited ${res.status}: ${res.stderr}`);
  }
  return res.json?.hookSpecificOutput?.permissionDecision ?? null;
}

// A repo whose main session is the milestone orchestrator: the marker
// lib/orchestrator.mjs looks for, in the repo's own git dir.
export function makeOrchestratorRepo() {
  const root = makeRepo();
  const gitDir = execFileSync("git", ["rev-parse", "--absolute-git-dir"], { cwd: root, encoding: "utf8" }).trim();
  const marker = join(gitDir, "warband-orchestrator");
  writeFileSync(marker, "");
  return { root, marker, guardLog: join(gitDir, "warband-guard-log.jsonl") };
}
