# Security of the website

For the version of 29 December 2026. Looked through and tested by the project itself. **Nobody outside has reviewed it.**

## What could go wrong at all

It is a folder of finished files. No server program, database, accounts, visitors' texts, cookies, counting, or services of others. So the usual ways in do not exist. What is left:

| Danger | What stops it | Tested |
|---|---|---|
| Foreign script on a page (XSS) | Documents have no script at all, and their rule `default-src 'none'` would not run one. Everything from a document is escaped; HTML inside Markdown is dropped | every page in Chrome; tests of the generator |
| Script typed into the search, or put into its address (`search.html?q=...`) | The app writes text, never HTML, and takes at most 2,000 letters | `<img src=x onerror=...>` typed, and `<b>` in the address, stay text in Chrome |
| A dangerous link inside an app | `web.link` takes `https:`, `http:`, `mailto:` and places on the same site. Anything else with a `:`, a `\\` or a `//` at the start is no link | seven tricks, such as `javascript:` with a line break, in Chrome |
| A program in the playground | Runs as SoftReed in WebAssembly, without files, network, or the page around it. An endless one is ended | tests of the browser engine |
| Something loaded from elsewhere | No foreign address in the rule. Letters, pictures, programs lie in the folder | Chrome counts requests on every page: none to others |
| Shown inside another site to trick a click | `X-Frame-Options: SAMEORIGIN`. Only the page *Try it* frames another page of this site | headers read as Netlify and Vercel read them |
| Files guessed as something else | `nosniff` | the same |
| Addresses given away | `no-referrer`; links to others only where they are named | the same |
| A changed download | There is none yet. With `release=FOLDER` every file is compared with `SHA256SUMS.txt` before it is offered, and its sum is shown | damaged file ends the build |
| Keys in the folder | None are needed. Searched for by pattern | no finding |
| A foreign package with a hole | The generator uses no package. `reed` itself has 120 crates in its list | `cargo audit` on 29 December 2026, against 1,709 known problems: none |
| Files of the workshop in the folder | The folder is emptied before each run. The packer refuses source maps, settings, databases, scripts and archives | it found and stopped files of an earlier run |
| Somebody reads along | Both services give HTTPS; `Strict-Transport-Security` tells browsers to stay with it | the header, with their programs; not on a real address |

## The rule of each kind of page

| Pages | Rule |
|---|---|
| Documents | `default-src 'none'`; own style, pictures, letters. No script. One form, which can only lead to this site (`form-action 'self'`) |
| *Try it* | the same, and one frame of this site |
| Search, playground, examples | no connection to anywhere. `script-src 'unsafe-inline' 'wasm-unsafe-eval'`, because each is one file |

## Not tested

- **On a real Netlify or Vercel address.** Their own programs read the settings here; nobody has looked at the answer of a real server.
- In Firefox and Safari. Everything ran in Chrome.
- With a real screen reader. The accessibility rules are checked by a program (axe), which finds only a part of the problems.
- By somebody from outside.

## What is weaker than it could be

- **The rules are in the page, not in a header.** Browsers follow both. But `frame-ancestors` counts only in a header; `X-Frame-Options` does that here.
- **The apps need `'unsafe-inline'`.** They never write text as HTML, but a mistake in the browser part of SoftReed would not be caught by a second wall there. The rule does not let it send anything away.
- **The playground is on the same address** as the documents. There is nothing to take there: no cookies, no accounts. If the site gets accounts one day, the playground must move to an address of its own first.
- **Whoever has your Netlify or Vercel account has the site.** Use two-factor sign-in.
- **A sum on the same site proves that a file arrived whole, not who made it.** For that a signature is needed ([options](../docs/adr/0034-trust.md)).
- **No contact for security yet** ([blocker B6](../docs/internal/release-checklist.md)), so there is no `security.txt`. It would point to nothing.
