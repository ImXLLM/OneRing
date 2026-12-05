---
name: web-research
description: Research the web with fetch_url — search via DuckDuckGo HTML, open sources, extract facts, and cite real URLs.
---

# Skill: web-research

Use the `fetch_url` tool. Never invent facts, quotes, numbers or URLs — cite only pages you actually fetched.

## Workflow
1. Search: fetch `https://html.duckduckgo.com/html/?q=<url-encoded query>` — the result HTML contains links. Extract candidate result URLs from the text.
2. Fetch 2-4 of the most promising sources with `fetch_url`. Long pages: read the stripped text and focus on the sections matching the question.
3. Cross-check any number/date/claim across at least two sources when it matters.
4. If a source fails to load, drop it — do not cite a page you could not read. If the topic needs fresher data, say what date the data is from.

## Output rules
- Answer in the user's language.
- Structure: direct answer first, then supporting details, then a "Sources" list of the exact URLs used.
- Mark anything uncertain as uncertain; never present estimates as facts.
