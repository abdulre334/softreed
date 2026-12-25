# Known limitations and open risks

## Language
- No user-defined traits. Generic code can only use `==`, `<` and map keys, or functions you pass in.
- No tuples, default arguments, bit operators (methods exist), pattern alternatives (`1 | 2`) or conditions on patterns.
- No shared mutable objects. Graphs need a list and indexes.
- Function values cannot change outer variables, and functions with `mut` parameters cannot be used as values.
- `Float` with different error types: `?` needs the same error type on both sides; use `.map_err`.
- A struct that can never be created (`struct A { a: A }`) is accepted without a warning.
- `-5.abs()` means `-(5.abs())`. Write `(-5).abs()`.
- Text length and slices count code points, so an emoji made of several counts as several.

## Compiler and tools
- Only the first syntax error of a file is shown. Type errors are shown all together.
- `match` coverage checking gives up on extremely complicated patterns and then asks for a `_` case.
- The formatter keeps your line breaks and does not split long lines.
- The prompt compiles everything again for each line and only imports `std` modules.
- No debugger, language server or documentation generator.

## Browser
- See [what does not exist yet](web-apps.md#what-does-not-exist-yet): no network, addresses, own styles, images or timers.
- Changes in long lists are found by position, so removing the first of many rows redraws the rest.
- `web.run` cannot be used in the prompt.

## Speed and memory
- An interpreter: see the [benchmarks](benchmarks.md) for how much slower than others.
- A value takes 16 bytes, also a `Bool` in a list.
- A variable keeps its value until its function ends or it is assigned again, not until its last use. Changing a list while such an old copy exists costs one full copy.
- `.len()` and `.slice()` on text read the whole text.

## Not verified
- Windows: the owner ran `run`, `new`, `test`, `fmt --check`, `check`, `repl` and `version` of the previous build on real Windows. The full test suite, `build` and `playground` have only been run under Wine.
- Browsers: tested in Google Chrome 159 on Linux only. Not in Chrome on Windows, nor in Firefox, Safari or Edge.
- macOS: never tried.
- The VS Code extension: files are valid JSON, never loaded in VS Code.
- The CI workflow has never run.

## Open risks
1. Value semantics may be too strict for real programs. Only use can tell.
2. The type checker is new code. Random testing found no hole; that is evidence, not proof.
3. One maintainer.
