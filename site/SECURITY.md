# Security of the website

For the version of 29 December 2026. Looked through and tested by the project itself. **Nobody outside has reviewed it.**

## What could go wrong at all

It is a folder of finished files. No server program, database, accounts, forms, visitors' texts, cookies, counting, or services of others. So the usual ways in do not exist. What is left:

| Danger | What stops it | Tested |
|---|---|---|
| Foreign script on a page (XSS) | Documents have no script at all, and their rule `default-src 'none'` would not run one. Everything from a document is escaped; HTML inside Markdown is dropped | every page in Chrome; tests of the generator |
| Script typed into the search | The app writes text, never HTML | `<img src=x onerror=...>` typed in Chrome stays text |
| A program in the playground | Runs as SoftReed in WebAssembly, without files, network, or the page around it. An endless one is ended | tests of the browser engine |
| Something loaded from elsewhere | No foreign address in the rule. Letters, pictures, programs lie in the folder | Chrome counts requests on every page: none to others |
| Shown inside another site to trick a click | `X-Frame-Options: SAMEORIGIN`. Only the page *Try it* frames another page of this site | headers read as Netlify and Vercel read them |
| Files guessed as something else | `nosniff` | the same |
| Addresses given away | `no-referrer`; links to others only where they are named | the same |
| A changed download | There is none yet. With `release=FOLDER` every file is compared with `SHA256SUMS.txt` before it is offered, and its sum is shown | damaged file ends the build |
| Keys in the folder | None are needed. Searched for by pattern | no finding |
| A foreign package | The generator uses no package. The apps are made by `reed` alone | |

## The rule of each kind of page

| Pages | Rule |
|---|---|
| Documents | `default-src 'none'`; own style, pictures, letters. No script, no form |
| *Try it* | the same, and one frame of this site |
| Search, playground, examples | no connection to anywhere. `script-src 'unsafe-inline' 'wasm-unsafe-eval'`, because each is one file |

## What is weaker than it could be

- **The rules are in the page, not in a header.** Browsers follow both. But `frame-ancestors` counts only in a header; `X-Frame-Options` does that here.
- **The apps need `'unsafe-inline'`.** They never write text as HTML, but a mistake in the browser part of SoftReed would not be caught by a second wall there. The rule does not let it send anything away.
- **The playground is on the same address** as the documents. There is nothing to take there: no cookies, no accounts. If the site gets accounts one day, the playground must move to an address of its own first.
- **Whoever has your Netlify or Vercel account has the site.** Use two-factor sign-in.
- **A sum on the same site proves that a file arrived whole, not who made it.** For that a signature is needed ([options](../docs/adr/0034-trust.md)).
- **No contact for security yet** ([blocker B6](../docs/release-checklist.md)), so there is no `security.txt`. It would point to nothing.
