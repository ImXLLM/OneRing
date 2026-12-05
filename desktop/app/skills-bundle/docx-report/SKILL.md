---
name: docx-report
description: Generate professional Word (.docx) documents and reports with Python python-docx — headings, styled tables, cover page, page setup.
---

# Skill: docx-report

Generate real .docx files with python-docx. Do not print the document as chat text — WRITE the file.

## Setup
Run `pip install python-docx` if the import fails. Always write a standalone Python script file, then run it.

## Rules for a professional document
1. Page setup first: A4 (21x29.7 cm), margins 2.5 cm.
2. Styles: set the default style font and size:
   ```python
   from docx import Document
   from docx.shared import Pt, Cm, RGBColor
   doc = Document()
   st = doc.styles['Normal']; st.font.name = 'Calibri'; st.font.size = Pt(11)
   ```
3. Structure: Cover (title, subtitle, date, author) -> page break -> optional TOC -> numbered headings (Heading 1/2) -> body paragraphs of 3-5 sentences -> tables with header shading -> conclusion.
4. Tables: `doc.add_table(rows, cols)`; bold the header row; set column widths; never leave empty cells.
5. Persian/RTL: set alignment RIGHT and add bidi:
   ```python
   from docx.oxml.ns import qn
   pPr = p._p.get_or_add_pPr(); pPr.append(pPr.makeelement(qn('w:bidi'), {}))
   ```
   Use a Persian-capable font ("Vazirmatn" if installed, else "Tahoma").
6. Numbers/dates must be real (compute or ask) — never invent figures. Verify the output opens:
   ```python
   d2 = Document(out_path); print(len(d2.paragraphs), len(d2.tables))
   ```
7. Save with a descriptive name; report the exact file name and size.
