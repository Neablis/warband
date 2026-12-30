import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { makeLooseDir, runHook } from "./fixture.mjs";

const GOOD = `- **Pushed:** claude/m41-part2-drawer-is-cards, 6c92e9a, PR 401
- **Red first:**

| edit | failure |
|---|---|
| dropped the card key | expected 3 cards, got 0 |

- **Checks run:** eslint, vitest (1 file) — passed
- **Judgement calls:** none
- **Left:** none
- **Closed:** this agent takes no follow-ups; unsubscribe from PR 401`;

const run = (payload) =>
  runHook("implementer-report-check.mjs", {
    hook_event_name: "SubagentStop",
    stop_hook_active: false,
    agent_type: "phase-implementer",
    ...payload,
  });

test("a report missing the sha or the red-first table blocks the stop", () => {
  for (const text of [
    GOOD.replace("6c92e9a, ", ""),
    GOOD.replace("**Red first:**", "**Tests:**"),
  ]) {
    const res = run({ last_assistant_message: text });
    assert.equal(res.status, 2);
    assert.match(res.stderr, /^finish: report the pushed sha and the red-first table \(edit → failure text\)/);
  }
});

test("a report with no Closed line blocks the stop and says what the line is for", () => {
  for (const text of [GOOD.replace(/\n- \*\*Closed:.*/, ""), GOOD.replace("**Closed:**", "This agent is closed:")]) {
    const res = run({ last_assistant_message: text });
    assert.equal(res.status, 2, text);
    assert.match(
      res.stderr,
      /a `Closed:` line: this agent takes no follow-ups; a new agent takes any fix\. Missing: a `Closed:` line\.$/m,
    );
  }
  assert.match(run({ last_assistant_message: "done" }).stderr, /Missing: the pushed sha, a Red first table, a `Closed:` line\./);
});

test("a complete report, a retry, another agent type or no agent type passes", () => {
  const bad = GOOD.replace("6c92e9a, ", "");
  assert.equal(run({ last_assistant_message: GOOD }).status, 0);
  assert.equal(run({ last_assistant_message: `Pushed ${"a".repeat(40)}\n## Red first\nx\nClosed: yes` }).status, 0);
  assert.equal(run({ last_assistant_message: bad, stop_hook_active: true }).status, 0);
  assert.equal(run({ last_assistant_message: bad, agent_type: "part-reviewer" }).status, 0);
  assert.equal(run({ last_assistant_message: bad, agent_type: undefined }).status, 0);
  assert.equal(run({ last_assistant_message: `## Exit: BLOCKED\n${bad}` }).status, 0);
});

test("a report over 3,000 characters is refused, one of 3,000 is not", () => {
  const pad = (n) => GOOD + "x".repeat(n - GOOD.length);
  assert.equal(run({ last_assistant_message: pad(3000) }).status, 0);
  for (const text of [pad(3001), `## Exit: BLOCKED\n${pad(3001)}`]) {
    const res = run({ last_assistant_message: text });
    assert.equal(res.status, 2);
    assert.match(res.stderr, /over 3,000 characters/);
  }
});

test("a long run of blank lines or asterisks is read in linear time", () => {
  // `^[\s#>*-]*\**red` overlapped `*` in both parts and let `\s` span lines,
  // so every line start rescanned the rest of the report.
  for (const filler of ["\n".repeat(60000), "*".repeat(60000)]) {
    const started = Date.now();
    const payload = {
      hook_event_name: "SubagentStop",
      stop_hook_active: false,
      agent_type: "phase-implementer",
      last_assistant_message: `${filler}\n${GOOD}`,
    };
    const res = runHook("implementer-report-check.mjs", payload, { timeout: 10000 });
    assert.equal(res.signal, null, "was killed");
    // Refused for its length alone: the three checks still read all of it.
    assert.equal(res.status, 2);
    assert.doesNotMatch(res.stderr, /Missing:/);
    assert.ok(Date.now() - started < 2000, `took ${Date.now() - started}ms`);
  }
});

const handback = (message, id = "toolu_1") => ({
  type: "assistant",
  message: { role: "assistant", content: [{ type: "tool_use", id, name: "SubagentHandback", input: { message } }] },
});
const closing = { type: "assistant", message: { role: "assistant", content: [{ type: "text", text: "Done." }] } };

/** A subagent transcript in the harness's layout, and the session transcript beside it. */
function transcripts(...records) {
  const dir = makeLooseDir();
  mkdirSync(join(dir, "session", "subagents"), { recursive: true });
  const agent = join(dir, "session", "subagents", "agent-abc.jsonl");
  writeFileSync(agent, records.map((r) => JSON.stringify(r)).join("\n") + "\n");
  return { agent, session: join(dir, "session.jsonl") };
}

const LONG = GOOD + "x".repeat(3001);

test("a report delivered through SubagentHandback is the one checked at the stop", () => {
  const { agent } = transcripts(handback(LONG), closing);
  const res = run({ agent_transcript_path: agent, last_assistant_message: "Done." });
  assert.equal(res.status, 2);
  assert.match(res.stderr, /over 3,000 characters/);
  const good = transcripts(handback(GOOD), closing);
  const ok = run({ agent_transcript_path: good.agent, last_assistant_message: "Done." });
  assert.equal(ok.status, 0, ok.stderr);
});

test("an unreadable transcript passes; one with no hand-back leaves the last message", () => {
  const missing = run({ agent_transcript_path: "/nonexistent/a.jsonl", last_assistant_message: "Done." });
  assert.equal(missing.status, 0, missing.stderr);
  const { agent } = transcripts(closing);
  assert.equal(run({ agent_transcript_path: agent, last_assistant_message: LONG }).status, 2);
});

test("before the call, a too-long hand-back is refused once, then let through", () => {
  const call = (records, message, id) => {
    const { session } = transcripts(...records);
    return run({
      hook_event_name: "PreToolUse",
      tool_name: "SubagentHandback",
      tool_input: { message },
      tool_use_id: id,
      agent_id: "abc",
      transcript_path: session,
    });
  };
  const first = call([handback(LONG)], LONG, "toolu_1");
  assert.equal(first.status, 2);
  assert.match(first.stderr, /over 3,000 characters/);
  const retry = call([handback(LONG), handback(LONG, "toolu_2")], LONG, "toolu_2");
  assert.equal(retry.status, 0, retry.stderr);
  assert.equal(call([], GOOD, "toolu_1").status, 0);
});
