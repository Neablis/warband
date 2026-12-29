// One parser for the roadmap files, shared by every command that reads them, so
// the tool that reports drift cannot drift from the tool that fixes it.
//
// The anchor contract: every reader finds its content by a heading, a marker or
// a line prefix in a file people edit by hand. When a heading changes, a regex
// does not crash, it finds nothing, and nothing looks exactly like "no work
// here". So every reader reports `anchorMissing: true` instead of an empty
// result, and the caller decides:
//   - a read-only caller (the session-start digest) prints a line and carries on;
//   - a writing caller (`milestone.mjs close`) throws, through assertAnchors().

import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

// --- shared helpers ---------------------------------------------------------

export function readLines(path) {
  if (!existsSync(path)) return null;
  try {
    return readFileSync(path, "utf8").split("\n");
  } catch {
    return null;
  }
}

/** Strips the markdown a heading or list item carries so a title reads as text. */
export function plain(text) {
  return String(text ?? "")
    .replace(/`/g, "")
    .replace(/\*\*/g, "")
    .replace(/~~/g, "")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/\s+/g, " ")
    .trim();
}

export function truncate(text, max) {
  return text.length <= max ? text : `${text.slice(0, max - 1).trimEnd()}…`;
}

/** Milestone ids are M<n> with an optional letter suffix: M9, M17, M11a, M18b. */
export function milestoneId(text) {
  const match = /\bM(\d+[a-z]?)\b/.exec(text ?? "");
  return match ? `M${match[1]}` : null;
}

/** `## Exit gate`, with an optional `Wave N` before it and at either heading depth. */
const EXIT_GATE_HEADING = /^#{2,3}\s+(?:wave\s+\d+\s+)?exit gate\b/i;

/** A checkbox line, with the struck-out (descoped) case called out. */
const CHECKBOX = /^\s*[-*]\s+\[( |x|X)\]\s*(.*)$/;

// --- readers ----------------------------------------------------------------

/**
 * The "Current milestone" line at the bottom of docs/milestones/README.md.
 * AGENTS.md designates that line the single source of truth for the number,
 * and the gate-close checklist's step 4 is what bumps it.
 */
export function readCurrentMilestone(root) {
  const rel = "docs/milestones/README.md";
  const lines = readLines(join(root, rel));
  if (!lines) return { rel, missing: true, anchorMissing: true };
  for (let i = lines.length - 1; i >= 0; i -= 1) {
    const match = /^Current milestone:\s*(.+?)\s*$/.exec(lines[i]);
    if (!match) continue;
    const label = plain(match[1]);
    return { rel, line: i + 1, label, id: milestoneId(label) };
  }
  return { rel, missing: true, anchorMissing: true };
}

/** The file for a milestone id, or null. */
export function milestoneFile(root, id) {
  if (!id) return null;
  try {
    const name = readdirSync(join(root, "docs/milestones")).find(
      (f) => f.startsWith(`${id}-`) && f.endsWith(".md"),
    );
    return name ? `docs/milestones/${name}` : null;
  } catch {
    return null;
  }
}

/**
 * How much of a milestone's exit gate is ticked, summed across every gate
 * heading in the file (see EXIT_GATE_HEADING on why there can be several).
 *
 * `anchorMissing` distinguishes "this milestone has no gate section" from
 * "this milestone's gate has zero boxes", which are very different facts and
 * which the previous implementation rendered identically.
 */
export function readMilestoneGate(root, id) {
  if (!id) return null;
  const rel = milestoneFile(root, id);
  if (!rel) return null;
  const lines = readLines(join(root, rel));
  if (!lines) return { rel, anchorMissing: true };

  const gates = [];
  let ticked = 0;
  let open = 0;
  let descoped = 0;

  for (let i = 0; i < lines.length; i += 1) {
    if (!EXIT_GATE_HEADING.test(lines[i])) continue;
    const heading = plain(lines[i].replace(/^#{2,3}\s+/, ""));
    const gate = { heading, line: i + 1, ticked: 0, open: 0, descoped: 0 };
    // The depth of THIS heading decides where its section ends: a `### Wave 2
    // exit gate` is closed by the next `###` or `##`, but a `## Exit gate` is
    // not closed by a `###` nested under it.
    const depth = /^###/.test(lines[i]) ? 3 : 2;
    const closer = depth === 3 ? /^#{2,3}\s/ : /^#{2}\s/;
    for (let j = i + 1; j < lines.length; j += 1) {
      if (closer.test(lines[j])) break;
      const box = CHECKBOX.exec(lines[j]);
      if (!box) continue;
      // A `- [ ] ~~…~~` box is scope struck out of the gate, not work
      // outstanding. The raw line is tested because plain() strips `~~`.
      if (/^~~/.test(box[2])) gate.descoped += 1;
      else if (box[1] === " ") gate.open += 1;
      else gate.ticked += 1;
    }
    ticked += gate.ticked;
    open += gate.open;
    descoped += gate.descoped;
    gates.push(gate);
  }

  if (gates.length === 0) return { rel, anchorMissing: true, ticked: 0, open: 0, descoped: 0, gates };
  return { rel, line: gates[0].line, ticked, open, descoped, gates };
}

/**
 * A row whose text says `PAUSED` keeps its place in the file but is not in the sequence — it is
 * neither current nor next until the word is removed.
 *
 * `first` is the first row in that sequence, i.e. what should be current.
 * `marker` is the explicit `← current milestone` row. They should agree; when
 * they do not, that is drift for a person to resolve (move the row or the
 * marker), and it is reported rather than picked between.
 */
export function readTodo(root) {
  const rel = "TODO.md";
  const lines = readLines(join(root, rel));
  if (!lines) return { rel, missing: true, anchorMissing: true };
  const order = [];
  const paused = [];
  let marker = null;
  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i];
    if (!/^\s*[-*]\s+\[/.test(line)) continue;
    if (!marker && /←\s*\**current milestone/i.test(line)) {
      marker = { line: i + 1, id: milestoneId(plain(line)) };
    }
    if (!/^\s*[-*]\s+\[ \]/.test(line)) continue;
    // Cut at the `←` marker: what follows it is commentary on the decision,
    // and the marker itself is reported on its own line above.
    const text = plain(line.replace(/^\s*[-*]\s+\[ \]\s*/, "")).split("←")[0];
    const id = /^\s*[-*]\s+\[ \]\s*\*\*(M\d+[a-z]?)\b/.exec(line)?.[1] ?? null;
    if (!id) continue;
    const row = { line: i + 1, id, text: truncate(text.trim(), 72) };
    if (/\bPAUSED\b/.test(line.split("←")[0])) paused.push(row);
    else order.push(row);
  }
  const first = order[0] ?? null;
  // No unchecked milestone at all means the roadmap is finished or the file
  // moved; either way a caller that writes must not proceed on the assumption.
  return { rel, first, order, paused, marker, anchorMissing: !first && !marker };
}

/**
 * STATUS.md's leading "where the work is" block only — the first few lines of
 * it, not the section. The file is large and this is the part that answers
 * "what is in flight"; everything else it says is a pointer to somewhere else.
 */
export function readStatus(root, { lineCount = 3, lineMax = 96 } = {}) {
  const rel = "docs/STATUS.md";
  const lines = readLines(join(root, rel));
  if (!lines) return { rel, missing: true, anchorMissing: true };
  const start = lines.findIndex((l) => /^##\s+Where the work is/i.test(l));
  if (start === -1) return { rel, missing: true, anchorMissing: true };
  const said = [];
  let end = lines.length;
  for (let i = start + 1; i < lines.length && said.length < lineCount; i += 1) {
    if (/^##\s/.test(lines[i])) {
      end = i;
      break;
    }
    const text = plain(lines[i]);
    // Tables and rules carry no sentence; a line ending in a colon is a
    // lead-in to content this digest is not going to print, and a lead-in with
    // nothing under it is worse than not printing it at all.
    if (!text || text.startsWith("|") || /^-{3,}$/.test(text) || text.endsWith(":")) continue;
    said.push(truncate(text, lineMax));
  }
  // `end` is only advanced by the `##` break above; when the loop stops
  // because it filled `said`, the block still runs to the next heading and
  // `mentions` must cover all of it or the STATUS drift check reads a
  // truncated body and reports a milestone missing that is present.
  if (end === lines.length) {
    for (let i = start + 1; i < lines.length; i += 1) {
      if (/^##\s/.test(lines[i])) {
        end = i;
        break;
      }
    }
  }
  const body = lines.slice(start, end).join(" ");
  return { rel, line: start + 1, said, mentions: body };
}

// --- drift ------------------------------------------------------------------

/**
 * Mismatches between the four places a milestone's state is recorded.
 */
export function findDrift({ milestone, todo, gate, status, inFlight = [] }) {
  const drift = [];
  const current = milestone.id;

  if (current && todo.marker?.id && todo.marker.id !== current) {
    drift.push(
      `TODO.md's "← current milestone" marker says ${todo.marker.id}, ` +
        `milestones/README.md says ${current}  [${todo.rel}:${todo.marker.line} vs ${milestone.rel}:${milestone.line}]`,
    );
  }
  if (current && todo.first?.id && todo.first.id !== current) {
    drift.push(
      `TODO.md's first unchecked item is ${todo.first.id}, not ${current} ` +
        `— the row order IS the execution order, so move the row (or the marker)  [${todo.rel}:${todo.first.line}]`,
    );
  }
  if (current && status.mentions && !new RegExp(`\\b${current}\\b`).test(status.mentions)) {
    drift.push(
      `STATUS.md's "Where the work is right now" never mentions ${current} — ` +
        `gate-close step 5  [${status.rel}:${status.line}]`,
    );
  }
  // A milestone built beside the current one is live work too.
  if (status.mentions !== undefined) {
    for (const m of inFlight) {
      if (new RegExp(`\\b${m.id}\\b`).test(status.mentions)) continue;
      drift.push(
        `${m.id} is in flight (${m.ticked}/${m.ticked + m.open}) but STATUS.md's ` +
          `"Where the work is right now" never mentions it  [${m.rel} vs ${status.rel}:${status.line}]`,
      );
    }
  }
  if (gate && gate.open === 0 && gate.ticked > 0 && todo.first?.id === current) {
    drift.push(
      `every ${current} exit-gate box is ticked but TODO.md still has it unchecked ` +
        `[${gate.rel}:${gate.line} vs ${todo.rel}:${todo.first.line}]`,
    );
  }
  return drift;
}


/**
 * Milestones with some gate boxes ticked and some open that are neither the
 * current milestone nor ticked done in TODO.md — work merged beside the
 * current milestone, which is exactly what a STATUS written about one
 * milestone forgets. A milestone at 0 ticked is scheduled, not in flight.
 */
export function inFlightMilestones(index) {
  return index.items
    .filter(
      (m) =>
        !m.isCurrent &&
        m.ticked !== true &&
        m.gate &&
        !m.gate.anchorMissing &&
        m.gate.ticked > 0 &&
        m.gate.open > 0,
    )
    .map((m) => ({ id: m.id, rel: m.rel, ticked: m.gate.ticked, open: m.gate.open }));
}

// --- candidates -------------------------------------------------------------

/**
 * docs/candidates.md, one record per `- **…` entry.
 *
 * The `state` field is the lifecycle `docs/milestones/README.md` states as a
 * rule: an entry absorbed into a milestone is "annotated in place and deleted
 * at those gates". Three states, and the distinction is what lets
 * `milestone close` prune safely:
 *
 *   unplaced  — nobody has committed to it
 *   placed    — absorbed into <milestone>, and that milestone's gate DELETES it
 *   scoped    — absorbed into <milestone>, but the entry does not ask to be
 *               deleted; it says so ("kept here only for…"), so leave it
 *
 * Only `placed` is ever auto-deleted. Reading "scoped" as "placed" would throw
 * away an entry whose author explicitly asked for it to survive.
 */
export function readCandidates(root, rel = "docs/candidates.md") {
  const lines = readLines(join(root, rel));
  if (!lines) return { rel, missing: true, anchorMissing: true, items: [] };

  const items = [];
  let cur = null;
  const push = () => {
    if (!cur) return;
    const flat = cur.lines.join(" ").replace(/\s+/g, " ");
    const deletes = /\b(M\d+[a-z]?)[\u2019']s gate deletes this entry/.exec(flat);
    const scoped = /\bnow scoped into (M\d+[a-z]?)\b/.exec(flat);
    const placedHeading = /^\s*-\s*\*\*PLACED[^*]*\bthis is (M\d+[a-z]?)\b/.exec(cur.lines[0]);
    cur.state = deletes ? "placed" : scoped ? "scoped" : "unplaced";
    cur.milestone = deletes?.[1] ?? scoped?.[1] ?? placedHeading?.[1] ?? null;
    // A PLACED heading with no "deletes this entry" sentence is still placed
    // work, but nothing asked for its deletion — treat it as scoped.
    if (cur.state === "unplaced" && placedHeading) cur.state = "scoped";
    cur.date = /\b(20\d\d-\d\d-\d\d)\b/.exec(flat)?.[1] ?? null;
    cur.title = truncate(plain(cur.lines[0].replace(/^\s*-\s*/, "")).replace(/\.$/, ""), 96);
    cur.bytes = cur.lines.reduce((n, l) => n + l.length + 1, 0);
    items.push(cur);
  };

  for (let i = 0; i < lines.length; i += 1) {
    if (/^-\s+\*\*/.test(lines[i])) {
      push();
      cur = { line: i + 1, lines: [lines[i]] };
    } else if (cur) {
      cur.lines.push(lines[i]);
    }
  }
  push();

  // An empty candidates file is legitimate (everything got placed); a file
  // whose entry syntax changed is not, and the two must not look alike.
  const anchorMissing = items.length === 0 && /^-\s/m.test(lines.join("\n"));
  return { rel, items, anchorMissing };
}

// --- the milestone index ----------------------------------------------------

/**
 * Every milestone: its id, title, file, gate tally and TODO tick state, joined
 * on the id. This is the table `docs/milestones/README.md` carries in prose
 * and `TODO.md` carries as checkboxes — read from both so a disagreement is
 * visible rather than picked.
 */
export function readMilestoneIndex(root) {
  const dir = join(root, "docs/milestones");
  let names;
  try {
    names = readdirSync(dir).filter((f) => /^M\d+[a-z]?-.*\.md$/.test(f));
  } catch {
    return { rel: "docs/milestones", anchorMissing: true, items: [] };
  }

  const todo = readTodo(root);
  const todoText = readLines(join(root, "TODO.md"))?.join("\n") ?? "";
  // An id can appear on more than one checkbox row (a finished sub-part beside
  // the milestone itself), and no rule picks the right one reliably.
  // So this does not pick. When rows for one id disagree, the tick state is
  // UNKNOWN and the ambiguity is reported.

  const ticks = new Map();
  const ambiguous = [];
  const rows = new Map();
  const todoLines = todoText.split("\n");
  for (let k = 0; k < todoLines.length; k += 1) {
    const m = /^\s*[-*]\s*\[( |x|X)\]\s*\*\*(M\d+[a-z]?)\b/.exec(todoLines[k]);
    if (!m) continue;
    const entry = { ticked: m[1] !== " ", line: k + 1, text: truncate(plain(todoLines[k]), 70) };
    rows.set(m[2], [...(rows.get(m[2]) ?? []), entry]);
  }
  for (const [id, found] of rows) {
    const states = new Set(found.map((r) => r.ticked));
    if (states.size === 1) ticks.set(id, found[0].ticked);
    else ambiguous.push({ id, rows: found });
  }

  const current = readCurrentMilestone(root);
  const items = names
    .map((name) => {
      const id = /^(M\d+[a-z]?)-/.exec(name)[1];
      const lines = readLines(join(dir, name)) ?? [];
      const h1 = lines.find((l) => /^#\s+\S/.test(l));
      const gate = readMilestoneGate(root, id);
      return {
        id,
        rel: `docs/milestones/${name}`,
        title: truncate(plain((h1 ?? id).replace(/^#\s+/, "")), 60),
        ticked: ticks.get(id),
        gate,
        isCurrent: current.id === id,
      };
    })
    .sort((a, b) => {
      const n = (x) => Number(/\d+/.exec(x.id)[0]);
      return n(a) - n(b) || a.id.localeCompare(b.id);
    });

  return { rel: "docs/milestones", items, current, todo, ambiguous, anchorMissing: items.length === 0 };
}

// --- the writing caller's gate ----------------------------------------------

export class AnchorError extends Error {
  constructor(missing) {
    super(
      `roadmap-read: ${missing.length} anchor(s) not found — refusing to continue.\n` +
        missing.map((m) => `  - ${m}`).join("\n") +
        `\n\nA reader located content by a heading or marker that is no longer there.\n` +
        `Nothing was written. Fix the anchor, or the file it points into, and re-run.`,
    );
    this.name = "AnchorError";
    this.missing = missing;
  }
}

/**
 * Throws unless every reader passed here found its anchor. Call this from any
 * command that WRITES. Read-only callers should check `anchorMissing`
 * themselves and degrade with a warning instead.
 */
export function assertAnchors(readers) {
  const missing = [];
  for (const [what, result] of Object.entries(readers)) {
    if (!result) {
      missing.push(`${what}: reader returned nothing`);
    } else if (result.anchorMissing) {
      missing.push(`${what}: anchor not found in ${result.rel ?? "(unknown file)"}`);
    }
  }
  if (missing.length > 0) throw new AnchorError(missing);
}
