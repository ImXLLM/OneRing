// MAIRON Code — skills system (mirrors Rust skills.rs)
'use strict';
const fs = require('fs');
const path = require('path');
const os = require('os');
const { configDir } = require('./config');

function parseSkillFile(p) {
  let content;
  try { content = fs.readFileSync(p, 'utf8'); } catch (e) { return null; }
  let name = '', desc = '', bodyStart = 0;
  if (content.startsWith('---')) {
    const end = content.slice(3).indexOf('---');
    if (end >= 0) {
      const front = content.slice(3, 3 + end);
      for (let line of front.split(/\r?\n/)) {
        line = line.trim();
        let m;
        if ((m = line.match(/^name:\s*(.*)$/))) name = m[1].trim().replace(/^"|"$/g, '');
        else if ((m = line.match(/^description:\s*(.*)$/))) desc = m[1].trim().replace(/^"|"$/g, '');
      }
      bodyStart = 3 + end + 3;
    }
  }
  if (!name) {
    name = path.basename(path.dirname(p));
  }
  if (!name) return null;
  if (!desc) desc = '(no description)';
  return { name, desc, body: content.slice(bodyStart).trim(), path: p };
}

// global ~/.mairon/skills/*/SKILL.md + project <cwd>/.mairon/skills/*/SKILL.md
function discover(cwd) {
  const roots = [];
  const globalSkills = path.join(configDir(), 'skills');
  if (fs.existsSync(globalSkills)) roots.push(globalSkills);
  if (cwd) {
    const proj = path.join(cwd, '.mairon', 'skills');
    if (fs.existsSync(proj)) roots.push(proj);
  }
  const out = [];
  for (const root of roots) {
    let entries = [];
    try { entries = fs.readdirSync(root, { withFileTypes: true }); } catch (e) { continue; }
    for (const e of entries) {
      const f = path.join(root, e.name, 'SKILL.md');
      if (e.isDirectory() && fs.existsSync(f)) {
        const s = parseSkillFile(f);
        if (s) {
          const i = out.findIndex(x => x.name === s.name);
          if (i >= 0) out.splice(i, 1);
          out.push(s);
        }
      }
    }
  }
  out.sort((a, b) => a.name.localeCompare(b.name));
  return out;
}

// copy bundled skills to ~/.mairon/skills/ on first run (never overwrites)
function installBundled(bundledDir) {
  try {
    const base = path.join(configDir(), 'skills');
    for (const name of fs.readdirSync(bundledDir, { withFileTypes: true })) {
      if (!name.isDirectory()) continue;
      const src = path.join(bundledDir, name.name, 'SKILL.md');
      const target = path.join(base, name.name, 'SKILL.md');
      if (fs.existsSync(src) && !fs.existsSync(target)) {
        fs.mkdirSync(path.dirname(target), { recursive: true });
        fs.copyFileSync(src, target);
      }
    }
  } catch (e) { /* non-fatal */ }
}

module.exports = { discover, installBundled, parseSkillFile };
