// Reads the smoke test result written by the app and fails the CI step on any error.
const fs = require("fs");
const path = require("path");
const file = path.join(process.argv[2] || "st/out", "result.json");
if (!fs.existsSync(file)) {
  console.error(`no result: ${file} (the app didn't finish the smoke test)`);
  process.exit(1);
}
const r = JSON.parse(fs.readFileSync(file, "utf8"));
for (const [k, v] of Object.entries(r.checks || {})) console.log(`${v ? "ok  " : "FAIL"} ${k}`);
for (const e of r.errors || []) console.error(`  ${e}`);
process.exit(r.ok ? 0 : 1);
