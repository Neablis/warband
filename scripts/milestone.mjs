#!/usr/bin/env node
// `node scripts/milestone.mjs close <id>`: the gate-close checklist, executed.
//
// Closing a milestone edits several files. Done by hand, one gets forgotten and
// the next session reads a stale file, so this does the mechanical edits: tick
// the TODO.md row, move the current marker, set "Current milestone", and prune
// the candidate entries this gate absorbed.
//
// It refuses to:
//   - close a milestone with open exit-gate boxes;
//   - close a milestone whose file has no `## Spend` block. `--no-spend
//     "<reason>"` is the one escape, and the reason is printed;
//   - write anything without --confirm. It prints the diff and stops;
//   - guess the next milestone. It reads it from TODO.md: the unticked rows, top
//     down, skipping PAUSED ones, are the order. `--next <id>` only asserts it.

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import {
  readCurrentMilestone,
  readMilestoneGate,
  readTodo,
  readStatus,
  readCandidates,
  readMilestoneIndex,
  milestoneFile,
  assertAnchors,
  plain,
} from "./lib/roadmap-read.mjs";
import { collect as surfaceRows } from "./surface-size.mjs";
// The marker has one definition, in the script that prints it. Importing is
// safe: session-metrics.mjs only runs main() when it is the entry point.
import { MILESTONE_SPEND_MARKER } from "./session-metrics.mjs";

const root = process.env.CLAUDE_PROJECT_DIR ?? process.cwd();

function read(rel) {
  try {
    return readFileSync(join(root, rel), "utf8");
  } catch {
    // The shared readers already refuse a missing TODO.md or milestones README before this point,
    // but docs/candidates.md has no such gate — readCandidates tolerates its absence and runs
    // LATER. Without this, a repo with no candidates file dies here on an unhandled ENOENT, after
    // the refusals have passed and with nothing said about why.
    console.error(`milestone close: ${rel} not found or unreadable. Nothing was written.`);
    process.exit(1);
  }
}

/** A minimal unified-diff view: only the lines that change, with context. */
function diffPreview(rel, before, after) {
  if (before === after) return null;
  const a = before.split("\n");
  const b = after.split("\n");
  const out = [];
  let i = 0;
  let j = 0;
  while (i < a.length || j < b.length) {
    if (a[i] === b[j]) {
      i += 1;
      j += 1;
      continue;
    }
    // Find the next resync point; a bounded look-ahead keeps this honest about
    // being a preview rather than a real diff algorithm.
    let k = 1;
    let resync = null;
    for (; k < 40 && !resync; k += 1) {
      if (a[i + k] !== undefined && a[i + k] === b[j]) resync = { da: k, db: 0 };
      else if (b[j + k] !== undefined && b[j + k] === a[i]) resync = { da: 0, db: k };
      else if (a[i + k] !== undefined && a[i + k] === b[j + k]) resync = { da: k, db: k };
    }
    const da = resync?.da ?? a.length - i;
    const db = resync?.db ?? b.length - j;
    for (let n = 0; n < da; n += 1) out.push(`  - ${a[i + n]}`);
    for (let n = 0; n < db; n += 1) out.push(`  + ${b[j + n]}`);
    i += da;
    j += db;
  }
  return { rel, lines: out };
}

// --- the five steps ---------------------------------------------------------

/**
 * Step 1 — tick the milestone in TODO.md.
 *
 * Returns `{ fatal }` when there is no row for the id at all, so nothing is
 * half-applied around a milestone that was never ticked.
 *
 * Already-ticked is NOT fatal: re-running a close that half-finished (say the
 * push failed) must be able to complete the remaining steps.
 */
function stepTickTodo(text, id) {
  const lines = text.split("\n");
  let hit = null;
  let anyRow = false;
  for (let i = 0; i < lines.length; i += 1) {
    const row = /^\s*[-*]\s*\[( |x|X)\]\s*\*\*(M\d+[a-z]?)\b/.exec(lines[i]);
    if (row && row[2] === id) anyRow = true;
    const m = /^(\s*[-*]\s*)\[ \](\s*\*\*)(M\d+[a-z]?)\b/.exec(lines[i]);
    if (!m || m[3] !== id) continue;
    // The milestone's own row is the last unticked one for this id. Ambiguity
    // here is fatal, not guessed: readMilestoneIndex reports it and close()
    // refuses before reaching this.
    hit = i;
  }
  if (hit === null && !anyRow) {
    return { text, fatal: `TODO.md has no row for ${id} at all — refusing before any write` };
  }
  if (hit === null) return { text, note: `TODO.md: ${id} already ticked` };
  lines[hit] = lines[hit].replace(/\[ \]/, "[x]");
  // The `← current milestone` marker moves off a closed milestone; step 4
  // puts it on the next one.
  lines[hit] = lines[hit].replace(/\s*←\s*\*\*current milestone\*\*/i, "");
  return { text: lines.join("\n"), note: `TODO.md:${hit + 1} ticked ${id}` };
}

/** Step 4 — bump "Current milestone" in docs/milestones/README.md. */
function stepBumpCurrent(text, nextId, nextTitle) {
  const lines = text.split("\n");
  for (let i = lines.length - 1; i >= 0; i -= 1) {
    if (!/^Current milestone:/.test(lines[i])) continue;
    lines[i] = `Current milestone: ${nextId} — ${nextTitle}`;
    return { text: lines.join("\n"), note: `milestones/README.md:${i + 1} -> ${nextId}` };
  }
  return { text, note: "milestones/README.md: no Current milestone line" };
}

/** Step 1b — put the marker on the next milestone's TODO row. */
function stepMoveMarker(text, nextId) {
  const lines = text.split("\n");
  for (let i = 0; i < lines.length; i += 1) {
    const m = /^(\s*[-*]\s*\[ \]\s*\*\*)(M\d+[a-z]?)\b/.exec(lines[i]);
    if (!m || m[2] !== nextId) continue;
    if (/←\s*\*\*current milestone\*\*/i.test(lines[i])) return { text, note: "marker already set" };
    lines[i] = `${lines[i].replace(/\s*$/, "")} ← **current milestone**`;
    return { text: lines.join("\n"), note: `TODO.md:${i + 1} marker -> ${nextId}` };
  }
  return { text, note: `TODO.md: no unticked row for ${nextId} to mark` };
}

/** Step 6 — prune candidate entries this gate deletes. */
function stepPruneCandidates(text, id, cands) {
  const doomed = cands.items.filter((i) => i.state === "placed" && i.milestone === id);
  if (doomed.length === 0) return { text, note: "no candidate entries to prune" };
  const lines = text.split("\n");
  const drop = new Set();
  for (const d of doomed) {
    for (let n = 0; n < d.lines.length; n += 1) drop.add(d.line - 1 + n);
  }
  return {
    text: lines.filter((_, k) => !drop.has(k)).join("\n"),
    note: `candidates.md: pruned ${doomed.length} entry/entries (${doomed.map((d) => d.milestone).join(", ")})`,
  };
}

// --- driver -----------------------------------------------------------------

function close(id, { confirm, nextId, noSpend }) {
  const readers = {
    "current milestone": readCurrentMilestone(root),
    "TODO.md": readTodo(root),
    "STATUS.md": readStatus(root),
    [`${id} exit gate`]: readMilestoneGate(root, id),
  };
  // Throws and names the file.
  assertAnchors(readers);

  const gate = readers[`${id} exit gate`];
  if (gate.open > 0) {
    console.error(
      `milestone close: ${id} has ${gate.open} unticked exit-gate box(es) ` +
        `[${gate.rel}:${gate.line}].\n` +
        `The gate is the definition of done. Closing around it is the bookkeeping ` +
        `without the meaning — tick the boxes, or amend the gate (Mitchell's call, recorded).`,
    );
    process.exit(1);
  }

  const hasSpend = read(gate.rel).split("\n").some((line) => line.trim() === MILESTONE_SPEND_MARKER);
  if (!hasSpend && !noSpend) {
    console.error(
      `milestone close: ${gate.rel} has no spend block (the line \`${MILESTONE_SPEND_MARKER}\`). ` +
        `Nothing was written.\n` +
        `  Run \`node scripts/session-metrics.mjs --milestone <orchestrator-transcript.jsonl>\` in the session ` +
        `that built ${id}, before its container is reclaimed, and paste the output into that file.\n` +
        `  If the transcripts are gone, or ${id} was built locally: --no-spend "<reason>".`,
    );
    process.exit(1);
  }

  const idx = readMilestoneIndex(root);
  const ambiguous = (idx.ambiguous ?? []).find((a) => a.id === id);
  if (ambiguous) {
    console.error(
      `milestone close: ${id} appears on ${ambiguous.rows.length} TODO.md rows with ` +
        `different tick states, so which row to tick is not knowable:\n` +
        ambiguous.rows.map((r) => `  TODO.md:${r.line}  ${r.text}`).join("\n") +
        `\nResolve the rows first; this refuses to guess.`,
    );
    process.exit(1);
  }

  // **The next milestone is the next unticked MILESTONE ROW in TODO.md**, skipping rows marked
  // PAUSED.
  //
  // `--next` survives as an ASSERTION, not an override: if it disagrees with
  // the rows, this refuses and says to move the row. Accepting it would put the
  // marker somewhere the rows do not agree with — the drift this closed.
  const todo = readers["TODO.md"];
  const sequence = todo.order.filter((row) => row.id !== id);
  const derived = sequence[0] ?? null;
  const pausedNote = todo.paused.length
    ? `  (skipped as PAUSED: ${todo.paused.map((row) => row.id).join(", ")})\n`
    : ``;

  if (!derived) {
    console.error(
      `milestone close: no unticked, un-paused milestone row follows ${id} in TODO.md, ` +
        `so there is nothing to make current. Nothing written.\n` +
        pausedNote +
        `  Add or un-pause the next milestone's row, then re-run.`,
    );
    process.exit(1);
  }
  if (nextId && nextId !== derived.id) {
    const known = idx.items.find((m) => m.id === nextId);
    console.error(
      (known
        ? `milestone close: --next ${nextId} disagrees with TODO.md's row order, whose next ` +
          `un-paused row is ${derived.id} [TODO.md:${derived.line}]. Nothing written.\n` +
          `  The rows ARE the order: move ${nextId}'s row above ${derived.id}'s (and record the ` +
          `reorder in docs/milestones/README.md), then re-run.\n`
        : `milestone close: --next ${nextId} is not a milestone in TODO.md. Nothing written.\n`) +
        pausedNote,
    );
    process.exit(1);
  }

  const next = idx.items.find((m) => m.id === derived.id);
  if (!next) {
    console.error(
      `milestone close: TODO.md's next row names ${derived.id}, which has no file in ` +
        `docs/milestones/. Nothing written.`,
    );
    process.exit(1);
  }
  console.log(`next: ${next.id} — the next un-paused row in TODO.md [TODO.md:${derived.line}]`);
  if (pausedNote) console.log(pausedNote.trimEnd());

  const files = {
    "TODO.md": read("TODO.md"),
    "docs/milestones/README.md": read("docs/milestones/README.md"),
    "docs/candidates.md": read("docs/candidates.md"),
  };
  const notes = [];
  notes.push(
    hasSpend
      ? `${gate.rel}: spend block present`
      : `${gate.rel}: NO spend block — closed with --no-spend: ${noSpend}`,
  );

  let r = stepTickTodo(files["TODO.md"], id);
  if (r.fatal) {
    // Before the write phase, and before any other step has run. A close that
    // applies three of its four edits is the failure this whole command
    // exists to prevent.
    console.error(`milestone close: ${r.fatal}.`);
    process.exit(1);
  }
  files["TODO.md"] = r.text;
  notes.push(r.note);

  r = stepMoveMarker(files["TODO.md"], next.id);
  files["TODO.md"] = r.text;
  notes.push(r.note);

  r = stepBumpCurrent(files["docs/milestones/README.md"], next.id, plain(next.title).replace(/^M\d+[a-z]?\s*—\s*/, ""));
  files["docs/milestones/README.md"] = r.text;
  notes.push(r.note);

  r = stepPruneCandidates(files["docs/candidates.md"], id, readCandidates(root));
  files["docs/candidates.md"] = r.text;
  notes.push(r.note);

  console.log(`MILESTONE CLOSE — ${id} (gate ${gate.ticked}/${gate.ticked} ticked), next: ${next.id}`);
  console.log("");
  for (const n of notes) console.log(`  · ${n}`);
  console.log("");

  const diffs = Object.entries(files)
    .map(([rel, after]) => diffPreview(rel, read(rel), after))
    .filter(Boolean);

  for (const d of diffs) {
    console.log(`--- ${d.rel}`);
    for (const l of d.lines) console.log(l);
    console.log("");
  }

  // Steps 3 and 5 are prose. They are listed, not done.
  console.log("STILL YOURS TO WRITE — this script does not invent prose:");
  console.log(`  3. the retro note, appended to ${milestoneFile(root, id)}`);
  console.log(`  5. docs/STATUS.md's "Where the work is right now" and "Next action"`);
  // Step 7 is conditional, and listed rather than done for the same reason as
  // 3 and 5: deciding which rule stopped paying rent is judgement. A gate close
  // is the calm cadence the surface wall lacks — without it, a first-read file
  // grows until the wall is red and the trim happens under pressure.
  for (const r of surfaceRows(root).filter((row) => row.near || row.over)) {
    console.log(
      `  7. retirement pass on ${r.rel} — ${Math.round((r.bytes / r.budget) * 100)}% of its budget` +
        " (docs/guidelines/retiring-a-rule.md)",
    );
  }
  console.log("");

  if (!confirm) {
    console.log("Nothing written. Re-run with --confirm to apply.");
    return;
  }
  for (const [rel, text] of Object.entries(files)) writeFileSync(join(root, rel), text);
  console.log(`Applied to ${diffs.length} file(s). Steps 3 and 5 above are still open.`);
}

function main() {
  const [cmd, id, ...rest] = process.argv.slice(2);
  if (cmd !== "close" || !id) {
    console.error('usage: node scripts/milestone.mjs close <id> [--next <id>] [--no-spend "<reason>"] [--confirm]');
    console.error("  Runs the gate-close checklist across TODO.md, milestones/README.md");
    console.error("  and candidates.md. Prints a diff and stops unless --confirm. The next");
    console.error("  milestone is TODO.md's next un-paused row; --next only asserts it.");
    console.error("  The milestone file must carry `node scripts/session-metrics.mjs --milestone` output;");
    console.error("  --no-spend records why it cannot.");
    process.exit(1);
  }
  const nextFlag = rest.indexOf("--next");
  // A value that is absent OR is itself a flag means the id was forgotten.
  // Without the second half, `--next --confirm` silently eats `--confirm` as
  // the id and reports "--confirm is not a milestone", which sends the reader
  // looking for a typo in the wrong word — and, worse, drops the confirm.
  const nextValue = nextFlag === -1 ? null : rest[nextFlag + 1];
  if (nextFlag !== -1 && (!nextValue || nextValue.startsWith("--"))) {
    console.error("milestone close: --next needs a milestone id. Nothing written.");
    process.exit(1);
  }
  // Same shape as --next, for the same reason, plus one more: the reason is
  // the whole point of the flag. An escape that accepts "" is a switch, and a
  // switch gets flipped without anybody writing down why the numbers are
  // missing.
  const noSpendFlag = rest.indexOf("--no-spend");
  const noSpendValue = noSpendFlag === -1 ? null : rest[noSpendFlag + 1];
  if (noSpendFlag !== -1 && (!noSpendValue || !noSpendValue.trim() || noSpendValue.startsWith("--"))) {
    console.error('milestone close: --no-spend needs a reason, e.g. --no-spend "built locally". Nothing was written.');
    process.exit(1);
  }
  close(id, {
    confirm: rest.includes("--confirm"),
    nextId: nextValue,
    noSpend: noSpendValue ? noSpendValue.trim() : null,
  });
}

main();
