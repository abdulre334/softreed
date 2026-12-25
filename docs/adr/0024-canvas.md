# 24. Drawings are a list of shapes
**Status:** accepted

**Decision.** `web.canvas(description, width, height, shapes)` shows a drawing made of rectangles, lines and circles in whole pixels. The page draws it on a `<canvas>`.

**Why.** Without it, programs built pictures from hundreds of boxes and CSS classes for digits. A list of shapes keeps the rule that a screen is a value: no drawing commands with side effects, and `update` and `view` stay testable.

**Safety.** The page accepts three kinds of shapes with numbers and a color. The color goes to `fillStyle`, which takes colors only; it is never read as HTML or CSS.

**Cost.** The whole drawing is sent and drawn again when one shape changes. Text, pictures and clicks on a place are left out until a program needs them.
