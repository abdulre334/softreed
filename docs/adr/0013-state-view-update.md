# 13. Apps are state, view and update
**Status:** accepted; the functions of `std.web` are experimental

**Decision.** `web.run(state, view, update)`. Screens are typed values that only `std.web` can create. Messages are the app's own enum. The page side has lists of allowed elements and attributes and never reads HTML.

**Rejected.** Direct access to page objects: shared and changing. HTML strings: injection, no events, no checks. Hidden component state: rules that no compiler checks.

**Cost.** Everything goes through one state; large apps need discipline. `view` builds the whole screen each time.
