#!/usr/bin/env node
// Win-rate matrix: the tracked regression tool for class balance.
//
//   node scripts/win-matrix.mjs              run the CI subset, diff vs baseline
//   node scripts/win-matrix.mjs --full       400 seeds, all cells (tuning runs)
//   node scripts/win-matrix.mjs --update "reason"   rewrite the baseline (deliberate)
//   node scripts/win-matrix.mjs --sweep arrow_slow_speed=1.0,0.6,0.5
//        run the CI subset under each tuning value, band-scored, no baseline write
//        a nested key names its block: --sweep heavy.splash_share=1.0,0.5,0.25
//        (also multishot_count, multishot_spread, quick.splash_radius, ...)
//
// Baseline: content/win-matrix.json. A cell flags when it moves more than
// 10 points from baseline or leaves its band; flags are warnings with a
// non-zero exit in CI mode so a tweak like the arc-shot change cannot
// silently imbalance the triangle. Updating the baseline requires a reason,
// recorded in the file.
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const args = process.argv.slice(2);
const full = args.includes('--full');
const updateAt = args.indexOf('--update');
const sweepAt = args.indexOf('--sweep');
const seeds = full ? 400 : 100;
const BASELINE = 'content/win-matrix.json';
const BATCH = existsSync('target/release/batch') ? 'target/release/batch' : null;
if (!BATCH) {
  console.error('build first: cargo build --release -p batch');
  process.exit(2);
}

const CLASSES = ['Shield', 'Warrior', 'Archer'];
const COUNTER = { 'Shield>Archer': 1, 'Archer>Warrior': 1, 'Warrior>Shield': 1 };

function pair(blue, red, count, blueLevel = 1, redLevel = 1) {
  const ranks = count >= 40 ? 4 : 2;
  return `(version: 1, groups: [
    (id: "blue", side: Blue, count: ${count}, class: ${blue}, levels: [${blueLevel}], order: Some(Advance), at: (-12.5, 0.0), shape: Line(ranks: ${ranks}, spacing: 1.2)),
    (id: "red", side: Red, count: ${count}, class: ${red}, levels: [${redLevel}], order: Some(Advance), at: (12.5, 0.0), shape: Line(ranks: ${ranks}, spacing: 1.2))])`;
}

function cells() {
  const out = [];
  for (const count of full ? [1, 10, 40] : [1, 10]) {
    for (const blue of CLASSES) {
      for (const red of CLASSES) {
        out.push({
          id: `${blue} v ${red} ${count}v${count}`,
          ron: pair(blue, red, count),
          band: blue === red ? [0.4, 0.6] : COUNTER[`${blue}>${red}`] ? [0.55, 0.8] : [0.2, 0.45],
        });
      }
    }
  }
  // One high level against N level 1, same class: the ratio Mitchell expects
  // to be similar across classes. Break-even N is read off the sweep.
  for (const cls of CLASSES) {
    for (const level of [5, 7, 9]) {
      for (const n of full ? [2, 3, 4, 6, 8, 12, 16] : [4, 8]) {
        out.push({
          id: `L${level} ${cls} v ${n}x L1 ${cls}`,
          ron: pair(cls, cls, 1, level, 1).replace(
            `count: 1, class: ${cls}, levels: [1], order: Some(Advance), at: (12.5`,
            `count: ${n}, class: ${cls}, levels: [1], order: Some(Advance), at: (12.5`,
          ),
          band: null,
        });
      }
    }
  }
  for (const name of ['archers-v-charge', 'shields-hold-ground', 'shields-flank-split', 'mixed-army']) {
    out.push({ id: `scenario ${name}`, scenario: name, band: null });
  }
  return out;
}

const dir = mkdtempSync(join(tmpdir(), 'win-matrix-'));
function run(cell, tuningPath) {
  let scenarioArg = cell.scenario;
  if (cell.ron) {
    scenarioArg = join(dir, `${cell.id.replaceAll(/[^a-z0-9]+/gi, '-')}.ron`);
    writeFileSync(scenarioArg, cell.ron);
  }
  const out = execFileSync(
    BATCH,
    ['--scenario', scenarioArg, '--fights', String(seeds), '--seed', '1', '--format', 'json',
     ...(tuningPath ? ['--tuning', tuningPath] : [])],
    { encoding: 'utf8' },
  );
  const parsed = JSON.parse(out);
  const s = parsed.runs[0];
  const wins = [s.blue_wins.count, s.red_wins.count];
  const draws = s.draws.count;
  const total = wins[0] + wins[1] + draws;
  return { blue: wins[0], red: wins[1], draws, rate: total ? wins[0] / total : 0 };
}

function ci95(rate, n) {
  return 1.96 * Math.sqrt((rate * (1 - rate)) / Math.max(n, 1));
}

function bandScore(results) {
  // Distance outside band, summed: the tuning objective. Lower is better.
  let score = 0;
  for (const r of results) {
    if (!r.band) continue;
    if (r.rate < r.band[0]) score += r.band[0] - r.rate;
    if (r.rate > r.band[1]) score += r.rate - r.band[1];
  }
  return score;
}

const list = cells();

if (sweepAt >= 0) {
  const [key, values] = args[sweepAt + 1].split('=');
  const base = readFileSync('content/tuning.ron', 'utf8');
  for (const value of values.split(',')) {
    const path = join(dir, `tuning-${key}-${value}.ron`);
    // A dotted key sweeps inside its block, so heavy.splash_share does
    // not land on quick's; a plain key is unique in the file.
    const [block, field] = key.includes('.') ? key.split('.') : [null, key];
    const pattern = block
      ? new RegExp(`(${block}:\\s*\\([^)]*?${field}:\\s*)[0-9.]+`)
      : new RegExp(`(${field}:\\s*)[0-9.]+`);
    const text = base.replace(pattern, `$1${value}`);
    if (text === base && !base.includes(`${key}: ${value}`)) {
      console.error(`sweep: ${key} not found as a number in content/tuning.ron`);
      process.exit(2);
    }
    writeFileSync(path, text);
    const results = list.map((c) => ({ ...c, ...run(c, path) }));
    console.log(`\n== ${key} = ${value}  band score ${bandScore(results).toFixed(3)}`);
    for (const r of results) console.log(`  ${r.id}: ${(r.rate * 100).toFixed(0)}% (${r.blue}/${r.red}/${r.draws})`);
  }
  process.exit(0);
}

const results = list.map((c) => ({ ...c, ...run(c) }));
for (const r of results) {
  const band = r.band ? ` band ${r.band[0] * 100}-${r.band[1] * 100}%` : '';
  console.log(`${r.id}: ${(r.rate * 100).toFixed(1)}% ±${(ci95(r.rate, seeds) * 100).toFixed(1)} (${r.blue}/${r.red}/${r.draws})${band}`);
}
console.log(`band score ${bandScore(results).toFixed(3)} (0 = every banded cell inside)`);

if (updateAt >= 0) {
  const reason = args[updateAt + 1];
  if (!reason) { console.error('--update needs a reason'); process.exit(2); }
  const prev = existsSync(BASELINE) ? JSON.parse(readFileSync(BASELINE, 'utf8')) : { history: [] };
  const next = {
    seeds,
    updated: new Date().toISOString().slice(0, 10),
    reason,
    cells: Object.fromEntries(results.map((r) => [r.id, { rate: +r.rate.toFixed(3), blue: r.blue, red: r.red, draws: r.draws }])),
    history: [...(prev.history ?? []), { date: prev.updated ?? null, reason: prev.reason ?? 'initial' }],
  };
  writeFileSync(BASELINE, `${JSON.stringify(next, null, 2)}\n`);
  console.log(`baseline written to ${BASELINE}: ${reason}`);
  process.exit(0);
}

if (!existsSync(BASELINE)) {
  console.log('no baseline yet: node scripts/win-matrix.mjs --update "initial baseline"');
  process.exit(0);
}
const baseline = JSON.parse(readFileSync(BASELINE, 'utf8'));
let flags = 0;
for (const r of results) {
  const was = baseline.cells[r.id];
  if (!was) continue;
  const move = r.rate - was.rate;
  const bandExit = r.band && (r.rate < r.band[0] || r.rate > r.band[1]);
  if (Math.abs(move) > 0.1 || bandExit) {
    flags += 1;
    console.log(`FLAG ${r.id}: ${(was.rate * 100).toFixed(0)}% -> ${(r.rate * 100).toFixed(0)}% (${move >= 0 ? '+' : ''}${(move * 100).toFixed(0)}pts)${bandExit ? ' outside band' : ''}`);
  }
}
console.log(flags ? `${flags} imbalance flag(s) vs baseline (${baseline.updated}: ${baseline.reason})` : 'no imbalance flags vs baseline');
process.exit(flags ? 1 : 0);
