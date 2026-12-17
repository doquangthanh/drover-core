#!/usr/bin/env node
// Checks design/features.json: every feature states where it stands in the web UI.
//   node design/check-parity.mjs   fails (exit 1) on a missing or invalid status, or an n/a without a reason
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const { features } = JSON.parse(readFileSync(join(here, "features.json"), "utf8"));

const STATUS = new Set(["done", "planned", "n/a"]);
const errors = [];
const ids = new Set();
for (const f of features) {
  if (ids.has(f.id)) errors.push(`${f.id}: duplicate id`);
  ids.add(f.id);
  if (!STATUS.has(f.web)) errors.push(`${f.id}: "web" must be done, planned or n/a (got ${JSON.stringify(f.web)})`);
  if (f.web === "n/a" && !f.reason) errors.push(`${f.id}: n/a needs a "reason"`);
}

const pad = (s, n) => String(s).padEnd(n);
console.log(`${pad("feature", 30)}web`);
for (const f of features) console.log(`${pad(f.id, 30)}${pad(f.web, 9)}${f.reason ? "  (" + f.reason + ")" : ""}`);
console.log(`\n${features.length} features, ${features.filter((f) => f.web !== "done").length} not done`);

if (errors.length) { console.error("\nfeatures.json problems:\n  " + errors.join("\n  ")); process.exit(1); }
