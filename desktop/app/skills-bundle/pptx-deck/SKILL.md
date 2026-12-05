---
name: pptx-deck
description: Build PowerPoint (.pptx) presentations with python-pptx — 16:9 slides, layouts, tables, speaker notes.
---

# Skill: pptx-deck

Produce real .pptx decks with python-pptx. Write a Python script file and run it.

## Setup
`pip install python-pptx` if needed.

## Rules
1. Start 16:9: `prs.slide_width = Inches(13.333); prs.slide_height = Inches(7.5)`.
2. Plan slides first (outline), then build: title slide, agenda, content slides (3-5 bullets max, short lines), section dividers, summary, thanks/contact.
3. Bullets: keep each bullet under ~90 characters; full sentences go in speaker notes:
   ```python
   slide.notes_slide.notes_text_frame.text = "Talking points..."
   ```
4. Consistency: one font family, one accent color, same title position on every slide. Set placeholder fonts explicitly for Persian (`font.name = 'Vazirmatn'` or 'Tahoma').
5. Tables via `slide.shapes.add_table(rows, cols, ...)`; style header row; no empty cells.
6. Verify after writing: reopen, print `len(prs.slides)` and count shapes per slide; confirm no placeholder text like "TODO" remains.
7. Report the file name and slide count to the user.
