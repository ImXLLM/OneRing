---
name: charts
description: Data charts with matplotlib/seaborn and structural diagrams with Mermaid — font handling for Persian/Chinese, publication-ready styling.
---

# Skill: charts

Pick the right tool: data charts -> matplotlib/seaborn PNG; flowcharts/mindmaps/org charts/sequence -> Mermaid code (render in any Mermaid viewer, or mermaid-cli if installed).

## Data charts (matplotlib)
1. Write a Python script file and run it. `pip install matplotlib` if needed.
2. Fonts — non-Latin labels must render correctly:
   ```python
   import matplotlib.font_manager as fm
   fm.fontManager.addfont('/path/to/Vazirmatn-Regular.ttf')   # Persian
   import matplotlib.pyplot as plt
   plt.rcParams['font.sans-serif'] = ['Vazirmatn', 'DejaVu Sans']
   plt.rcParams['axes.unicode_minus'] = False
   ```
   (Chinese: Noto Sans SC. If the font file is missing, download Vazirmatn first or fall back to English labels.)
3. Use `constrained_layout=True`; do NOT also call `tight_layout()`/`subplots_adjust()`.
4. Styling: dpi >= 150, grid on y-axis only, no chartjunk; legends with `bbox_to_anchor` outside the plot when they would overlap.
5. Chart choice: trend->line, comparison->bar, composition->stacked/pie (<=6 slices), distribution->histogram, relationship->scatter. Never 3D-pie.
6. Persian text in labels: it renders fine (shaping is handled by matplotlib's text engine); keep titles short.
7. Verify the PNG exists and is non-empty (file size check), report dimensions.

## Structural diagrams (Mermaid)
Output fenced ```mermaid blocks: `flowchart TD`, `mindmap`, `sequenceDiagram`, `erDiagram`, `gantt`. Keep node labels short; one direction per diagram; never mix RTL and LTR labels in one node.
