---
name: pdf-doc
description: Generate PDF reports with ReportLab — multi-page layout, styled headings, tables, TOC; Persian/Arabic font support.
---

# Skill: pdf-doc

Generate real PDFs with ReportLab (Platypus flowables). Write a Python script file and run it.

## Setup
`pip install reportlab` if needed.

## Rules
1. Base template:
   ```python
   from reportlab.lib.pagesizes import A4
   from reportlab.lib.styles import getSampleStyleSheet, ParagraphStyle
   from reportlab.platypus import SimpleDocTemplate, Paragraph, Spacer, Table, TableStyle, PageBreak
   from reportlab.lib.units import cm
   from reportlab.lib import colors
   ```
2. Every text goes through `Paragraph(..., style)` — never `canvas.drawString` for long text.
3. Fonts: for Latin, the base-14 fonts (Helvetica) are fine. For Persian/Arabic you MUST register a real TTF:
   ```python
   from reportlab.pdfbase import pdfmetrics
   from reportlab.pdfbase.ttfonts import TTFont
   pdfmetrics.registerFont(TTFont('Vazirmatn', 'Vazirmatn-Regular.ttf'))
   ```
   If no Persian font file exists locally, download Vazirmatn once (`https://github.com/rastikerdar/vazirmatn/releases`) and register it. Raw Arabic-script text with Helvetica shows as garbage — never ship that.
4. RTL paragraphs need arabic-reshaper + python-bidi (`pip install arabic-reshaper python-bidi`):
   ```python
   import arabic_reshaper; from bidi.algorithm import get_display
   Paragraph(get_display(arabic_reshaper.reshape(text)), style)
   ```
   Apply bold/superscript with ReportLab tags (`<b>`, `<super>`), not Unicode lookalikes.
5. Tables: `Table(data, colWidths=[...])` with a `TableStyle` (GRID, header background). No empty cells.
6. Page breaks only between major parts; add page numbers via an `onPage` callback.
7. Verify: reopen with `pypdf` (print page count) or check file size > 5 KB; report the file name to the user.
