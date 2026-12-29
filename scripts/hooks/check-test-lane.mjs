import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { parseStdin, readAll } from "./lib/run-context.mjs";
import { parseShell } from "./lib/shell.mjs";
import { recordGuard } from "./lib/guard-log.mjs";

// PreToolUse hook (matcher: Bash). Refuses a whole-workspace cargo test or
// clippy: it builds Bevy, and the milestone's one full run is CI's, on the top
// part (AGENTS.md, "Verification scales to the change"). Name the packages the
// change touches instead: `cargo test -p sim`.
//
// Passes: any `-p`/`--package`/`--manifest-path`, a run from inside one crate,
// and `FULL_SUITE=1 cargo test`, the deliberate override. Exit 2 blocks;
// anything it cannot work out exits 0.

const HEAVY = new Set(["test", "t", "clippy", "nextest"]);
const NARROW = /^(?:-p.*|--package(?:=.*)?|--manifest-path(?:=.*)?|--help|-h)$/;

try {
  const payload = parseStdin(await readAll(process.stdin));
  const command = String(payload?.tool_input?.command ?? "");
  if (!/\bcargo\b/.test(command) || /\bFULL_SUITE=1\b/.test(command)) process.exit(0);

  const wide = parseShell(command).some(({ words }) => {
    if (words[0]?.split("/").pop() !== "cargo") return false;
    const args = words.slice(1).filter((w) => !w.startsWith("+"));
    if (!HEAVY.has(args[0])) return false;
    const own = args.includes("--") ? args.slice(0, args.indexOf("--")) : args;
    if (own.includes("--workspace") || own.includes("--all")) return true;
    if (own.some((a) => NARROW.test(a))) return false;
    // A bare run covers the workspace only from the folder that defines it.
    const manifest = join(String(payload.cwd ?? process.cwd()), "Cargo.toml");
    return existsSync(manifest) && /^\[workspace\]/m.test(readFileSync(manifest, "utf8"));
  });
  if (!wide) process.exit(0);

  recordGuard(payload.cwd, "check-test-lane", "deny");
  console.error(
    "This runs the whole workspace, Bevy included. Run only what the change touches: " +
      "`cargo test -p sim`, or `-p view`. CI runs the full suite once, on the milestone's top part. " +
      "If you really need it here: `FULL_SUITE=1 cargo test --workspace`.",
  );
  process.exit(2);
} catch {
  process.exit(0);
}
