# 26. Keys, places on a canvas, and the clipboard
**Status:** accepted

**Decision.** `.on_key`, `.on_point` and `web.copy`. They send ordinary messages to `update`, like a button.

**Why.** A game had to read W A S D from a text field, and a color tool had to ask people to press Ctrl+C. Both are workarounds for something missing.

**Rules**
- An app does not hear what is typed into fields, nor shortcuts with Ctrl, Alt or the Windows key. Letting go of a key is reported, also when the window loses the focus, so that no key stays down.
- An app can fill the clipboard only after a click or key, and cannot read it.
- A canvas counts in its own pixels, however large it is shown.

**Left out:** reading the clipboard (private), key codes of the keyboard layout, several fingers at once, and files. Files came in rc.6: `web.file_field` and `web.save_file`.
