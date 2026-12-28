---
name: spec-drawings
description: Clean technical drawings that show the parts and measurements of a component or product
when: dimension drawing, spec sheet, anatomy, blueprint look, redline, "show the measurements"
order: 12
sources: dimensional-drawing
---
# Spec drawings

A calm, exact sheet in the style of an engineering drawing: black lines on white, greys only, no accent colour (unless they ask for another look).

- Measure the real thing first: inspect the component on the canvas, or use the numbers given. Never guess a number; write [TBD].
- Sheet 1700 x 1060 (or their size). Notes top left, main view in the centre at the largest scale, details around it, a table of values on the right, title block at the top.
- Views to choose from: main view with measurements; enlarged details in a dashed circle with a letter; an exploded view of the layers; front, side and top for products.
- Use short codes on the drawing (S1 spacing, H1 height, R1 radius, W width) and explain each in the table: code, name, value. Every code on the drawing appears in the table.
- Show slots rather than real text: TITLE, ICON, CONTENT, ACTION. Mark what stretches (FILL) and what fits its content (HUG).

Lines: object 1.6 px; measurements 0.7 px; helper lines 0.55 px, starting 3 px away from the object. Solid arrowheads 7 px. Dashes for slots, dash-dot for centre lines. Labels 11 px or larger on a white patch so lines don't cross them. View titles in small capitals.

Before handing over: sums add up (parts = total), no labels overlap, nothing crosses the border. Tell the designer which [TBD] values are missing.
