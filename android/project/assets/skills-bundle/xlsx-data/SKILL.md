---
name: xlsx-data
description: Build Excel (.xlsx) workbooks with openpyxl — data sheets, live formulas, styled headers, embedded charts.
---

# Skill: xlsx-data

Produce real .xlsx workbooks with openpyxl. Write a Python script file and run it; do not fake output.

## Setup
`pip install openpyxl` if needed.

## Rules
1. One concern per sheet; descriptive sheet names (no "Sheet1").
2. Header row: bold, white font on dark fill, frozen (`ws.freeze_panes = "A2"`), autofilter on.
3. Numbers as real numbers (never strings), `ws.column_dimensions[...].width` for readable columns.
4. Totals/statistics as LIVE formulas, not precomputed constants: `ws["B20"] = "=SUM(B2:B19)"`.
5. Charts:
   ```python
   from openpyxl.chart import BarChart, LineChart, PieChart, Reference
   ch = BarChart(); ch.title = "Monthly sales"
   ch.add_data(Reference(ws, min_col=2, min_row=1, max_row=13), titles_from_data=True)
   ch.set_categories(Reference(ws, min_col=1, min_row=2, max_row=13))
   ws.add_chart(ch, "E2")
   ```
6. Validation: reopen the file after writing, print sheet names, dims, and check every formula cell is non-empty. Never deliver a workbook with empty required cells.
7. Persian text works out of the box (UTF-8); set `ws.sheet_view.rightToLeft = True` for RTL sheets.
