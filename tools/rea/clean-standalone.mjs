#!/usr/bin/env node
/**
 * REA cleanup of the Next.js release artifacts — strips every source map and
 * test artifact from the standalone bundles.
 *
 * REA filter: javascript.source_maps → "Do not ship source maps beside the
 * release." (also javascript.test_artifacts — never ship test bundles).
 *
 * Usage:
 *   node tools/rea/clean-standalone.mjs                 # clean ALL 3 apps (web, admin, miniapp)
 *   node tools/rea/clean-standalone.mjs <standalone-dir>  # clean one directory (legacy build hook)
 *
 * In all-targets mode both `.next/standalone/**` and `.next/server/**` are
 * swept per app, so no `*.map` or test chunk survives anywhere in the tree.
 */
import { existsSync, readdirSync, rmSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const TOOLS_DIR = dirname(fileURLToPath(import.meta.url));
const MONOREPO = resolve(TOOLS_DIR, "../..");

const APPS = ["apps/web", "apps/admin", "apps/miniapp"];
const TEST_ARTIFACT = /\.(test|spec)\.[cm]?js$/;
const TEST_DIRS = new Set(["__tests__", "__mocks__", "coverage"]);

let removedMaps = 0;
let removedTests = 0;

function sweep(dir) {
  if (!existsSync(dir)) return;
  for (const entry of readdirSync(dir)) {
    const full = join(dir, entry);
    let st;
    try {
      st = statSync(full);
    } catch {
      continue; // vanished mid-walk — nothing to clean
    }
    if (st.isDirectory()) {
      if (TEST_DIRS.has(entry)) {
        rmSync(full, { recursive: true, force: true });
        removedTests += 1;
        continue;
      }
      sweep(full);
    } else if (entry.endsWith(".map")) {
      rmSync(full);
      removedMaps += 1;
    } else if (TEST_ARTIFACT.test(entry)) {
      rmSync(full);
      removedTests += 1;
    }
  }
}

if (process.argv[2]) {
  // legacy single-directory mode (Next build hook: `clean-standalone.mjs .next/standalone`)
  sweep(resolve(process.argv[2]));
  console.log(
    `REA clean-standalone: removed ${removedMaps} source map(s) + ${removedTests} test artifact(s) from ${process.argv[2]}`,
  );
} else {
  for (const app of APPS) {
    const appDir = join(MONOREPO, app);
    for (const sub of [".next/standalone", ".next/server", ".next/static"]) {
      sweep(join(appDir, sub));
    }
    console.log(
      `REA clean-standalone: ${app} — ${removedMaps} map(s) + ${removedTests} test artifact(s) removed so far`,
    );
  }
  console.log(
    `REA clean-standalone TOTAL: ${removedMaps} source map(s) + ${removedTests} test artifact(s) across ${APPS.length} apps`,
  );
}
