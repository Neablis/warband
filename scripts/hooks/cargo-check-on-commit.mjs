import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { delimiter, join, resolve } from "node:path";
import { parseStdin, readAll } from "./lib/run-context.mjs";
import { gitSubcommandArgs, parseShell } from "./lib/shell.mjs";

// PreToolUse hook (matcher: Bash). Before a `git commit` that carries Rust,
// checks formatting and that the touched packages compile, and blocks (exit 2)
// with the errors if not. A commit with no .rs or Cargo file costs one git diff.
//
// A change in crates/sim checks the whole workspace, because every other
// package uses it. The `ci` profile, so Bevy is not built a second time in
// `dev` beside the one the tests and clippy use. It checks the working tree, so an error in a file the commit
// leaves out blocks it too. Fails open, and says so, when cargo is missing or
// there is no workspace yet: this is an early signal, CI is the verdict.

const payload = parseStdin(await readAll(process.stdin));
const segments = parseShell(String(payload?.tool_input?.command ?? ""));
const commitAt = segments.findIndex((seg) => gitSubcommandArgs(seg, "commit"));
if (commitAt === -1) process.exit(0);

// Where the commit runs: the session's cwd, moved by a literal `cd` before it
// and by the commit's own `git -C`.
const literal = (arg) => typeof arg === "string" && arg !== "" && !/^[-~]|[$`]/.test(arg);
let where = String(payload?.cwd ?? process.cwd());
for (const { words } of segments.slice(0, commitAt)) {
  if ((words[0] === "cd" || words[0] === "pushd") && literal(words[1])) where = resolve(where, words[1]);
}
const { words } = segments[commitAt];
for (let i = 1; i < words.length && words[i] !== "commit"; i += 1) {
  if (words[i] === "-C" && literal(words[i + 1])) where = resolve(where, words[(i += 1)]);
}

let root;
let files;
try {
  const git = (args, cwd) => execFileSync("git", args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
  const lines = (out) => out.split("\n").filter(Boolean);
  root = git(["rev-parse", "--show-toplevel"], where).trim();
  files = lines(git(["diff", "--cached", "--name-only", "--no-renames"], root));
  // `commit -a`, or `git add … && git commit`, commits what is not staged yet.
  const all = gitSubcommandArgs(segments[commitAt], "commit").some((a) => a === "--all" || /^-[a-zA-Z]*a/.test(a));
  const adds = segments.slice(0, commitAt).some((seg) => gitSubcommandArgs(seg, "add"));
  if (all || adds) files.push(...lines(git(["diff", "--name-only", "--no-renames"], root)));
  if (adds) files.push(...lines(git(["ls-files", "--others", "--exclude-standard"], root)));
} catch {
  process.exit(0); // not a checkout, or git failed: git will say so itself
}

const rust = files.filter((f) => /\.rs$|(?:^|\/)Cargo\.(?:toml|lock)$/.test(f));
if (rust.length === 0 || !existsSync(join(root, "Cargo.toml"))) process.exit(0);

// rustup adds ~/.cargo/bin in a shell profile, which a hook does not read.
const env = { ...process.env, PATH: `${process.env.PATH ?? ""}${delimiter}${join(homedir(), ".cargo", "bin")}` };
const cargo = (args) => spawnSync("cargo", args, { cwd: root, env, encoding: "utf8" });
if (cargo(["--version"]).error) {
  console.error("cargo-check-on-commit: skipped, cargo is not installed.");
  process.exit(0);
}

const packages = new Set();
let whole = false;
for (const f of rust) {
  const dir = /^(?:crates|apps)\/[^/]+/.exec(f)?.[0];
  if (!dir || dir === "crates/sim") {
    whole = true;
    continue;
  }
  try {
    const name = /^name\s*=\s*"([^"]+)"/m.exec(readFileSync(join(root, dir, "Cargo.toml"), "utf8"))?.[1];
    if (name) packages.add(name);
    else whole = true;
  } catch {
    whole = true; // the package was removed: whatever used it is what breaks
  }
}

const target = whole ? ["--workspace"] : [...packages].flatMap((p) => ["-p", p]);
for (const args of [["fmt", "--all", "--check"], ["check", "--profile", "ci", "--quiet", "--tests", ...target]]) {
  const res = cargo(args);
  if (res.status === 0) continue;
  const out = `${res.stdout ?? ""}${res.stderr ?? ""}`.trim().split("\n");
  console.error(
    `\`cargo ${args.join(" ")}\` failed; the commit was not made.\n\n${out.slice(0, 40).join("\n")}` +
      (out.length > 40 ? `\n… ${out.length - 40} more line(s)` : ""),
  );
  process.exit(2);
}
process.exit(0);
