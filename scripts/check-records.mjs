#!/usr/bin/env node
// Two walls over the numbered records other files cite. One number shared by
// two records is a citation nobody can resolve, and two branches picking a
// number at once is how it happens.
//
//   ADRs:          docs/architecture/ADR-NNN-<slug>.md, one file per number.
//   Known issues:  docs/known-issues/{open,resolved,dormant}/KI-YYYYMMDD-<x>-<slug>.md
//                  with a first heading that starts with the same id.

import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const ADR = /^ADR-(\d{3})-[a-z0-9-]+\.md$/;
const KI = /^(KI-\d{8}-[a-z]{1,2})-[a-z0-9-]+\.md$/;

const markdown = (dir) => (existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith(".md") && f !== "README.md") : []);

/** Every problem with the ADRs and known issues under `root`, one line each. */
export function problems(root) {
  const found = [];
  const owners = new Map();
  const claim = (id, rel) => {
    if (owners.has(id)) found.push(`${id} is used by both ${owners.get(id)} and ${rel}`);
    else owners.set(id, rel);
  };

  for (const file of markdown(join(root, "docs/architecture"))) {
    if (!file.startsWith("ADR-")) continue;
    const rel = `docs/architecture/${file}`;
    const m = ADR.exec(file);
    if (m) claim(`ADR-${m[1]}`, rel);
    else found.push(`${rel}: name it ADR-NNN-<slug>.md`);
  }

  for (const state of ["open", "resolved", "dormant"]) {
    for (const file of markdown(join(root, "docs/known-issues", state))) {
      const rel = `docs/known-issues/${state}/${file}`;
      const m = KI.exec(file);
      if (!m) {
        found.push(`${rel}: name it KI-YYYYMMDD-<letter>-<slug>.md`);
        continue;
      }
      claim(m[1], rel);
      const heading = readFileSync(join(root, rel), "utf8").split("\n").find((l) => l.startsWith("#")) ?? "";
      if (!new RegExp(`^#+ ${m[1]}\\b`).test(heading)) found.push(`${rel}: its first heading must start with ${m[1]}`);
    }
  }
  return found;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const found = problems(process.cwd());
  for (const line of found) console.error(line);
  if (found.length > 0) {
    console.error("\nGive the newer record the next free number and update its citations. Merge main before picking one.");
    process.exit(1);
  }
  console.log("records OK");
}
