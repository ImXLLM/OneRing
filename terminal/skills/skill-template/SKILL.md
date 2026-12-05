---
name: skill-template
description: How to write a NEW skill for MAIRON Code — the SKILL.md format and best practices. Use as a starting point to create skills.
---

# Skill: skill-template

Creating a new skill for MAIRON Code takes one file.

## Steps
1. Make a folder: `~/.mairon/skills/<skill-name>/` (global) or `.mairon/skills/<skill-name>/` (project-only).
2. Create `SKILL.md` inside it with frontmatter:
   ```
   ---
   name: my-skill
   description: One line that tells the agent WHEN to load this skill.
   ---
   # Skill: my-skill
   ...instructions...
   ```
3. Restart the agent (or start a new session) — the skill auto-appears in /skills and in the agent's skill list.

## Format rules
- `name`: lowercase, hyphens, no spaces.
- `description`: critical — this is what the agent sees in the system prompt. Write it like a trigger: "Use when the user wants X" / "Y with tool Z".
- Body: imperative, concrete steps, code blocks for snippets. Keep under ~120 lines (it is injected fully into context when loaded).
- The skill runs on the user's machine: prefer zero-dependency or pip-installable Python; never reference tools that do not exist here.

## Ideas
code-review (checklist), git-flow (branch/commit message conventions), release-notes (changelog format), api-docs (OpenAPI skeleton), unit-test (pytest patterns).
