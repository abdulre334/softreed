// Starts a SoftReed app inside a page that is there already. Made by `reed build --part`.
//   <div data-reed-part="@@NAME@@"> what people see before </div>
//   <script src="@@NAME@@.js" defer></script>
// With data-start="use" nothing is loaded before somebody points at the place, enters it, or
// opens the popover around it. With data-keys the keys / and Ctrl+K open that popover.
(() => {
  "use strict";
  const from = document.currentScript.src;
  const near = (name) => new URL(name, from).href;
  let code;
  const load = () => code ||= new Promise((done, failed) => {
    const s = document.createElement("script");
    s.src = near("@@CODE@@");
    s.onload = done; s.onerror = () => { code = null; s.remove(); failed(new Error("cannot load " + s.src)); };
    document.head.append(s);
  });
  let engine;
  const wasm = () => engine ||= fetch(near("@@ENGINE@@")).then((a) => { if (!a.ok) throw new Error("status " + a.status); return a.arrayBuffer(); }).catch((e) => { engine = null; throw e; });
  for (const place of document.querySelectorAll('[data-reed-part="@@NAME@@"]')) {
    const pop = place.closest("[popover]");
    let begun = false;
    const begin = () => {
      if (begun) return;
      begun = true;
      place.dataset.state = "loading";
      Promise.all([wasm(), load()]).then(([bytes]) => reedParts["@@NAME@@"](place, bytes), (e) => {
        // What was there before still works; the next try may succeed.
        begun = false; place.dataset.state = "failed"; console.warn(e.message);
      });
    };
    if (place.dataset.start !== "use") begin();
    for (const kind of ["focusin", "pointerenter"]) place.addEventListener(kind, begin);
    if (!pop) continue;
    let before = "";
    pop.addEventListener("beforetoggle", (e) => { if (e.newState === "open") { before = place.querySelector("input")?.value; begin(); } });
    // Ready to type, each time it opens. This comes a moment later, and what was typed by then must
    // not be selected, or the next letter would replace it.
    pop.addEventListener("toggle", (e) => { const f = e.newState === "open" && place.querySelector("input"); if (f && f.value === before) { f.focus(); f.select(); } });
    // A link may lead to another part of the same page.
    pop.addEventListener("click", (e) => { if (e.target.closest("a[href]")) pop.hidePopover(); });
    for (const b of document.querySelectorAll("[popovertarget]")) {
      if (b.getAttribute("popovertarget") === pop.id) for (const kind of ["focus", "pointerenter"]) b.addEventListener(kind, begin);
    }
    if (place.dataset.keys !== undefined) addEventListener("keydown", (e) => {
      const typing = e.target instanceof HTMLElement && (e.target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(e.target.tagName));
      const wanted = e.key === "/" && !typing && !e.ctrlKey && !e.metaKey && !e.altKey || e.key.toLowerCase() === "k" && (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey;
      if (wanted && !e.isComposing) { e.preventDefault(); pop.showPopover(); }
    });
  }
})();
