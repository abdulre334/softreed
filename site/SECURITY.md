# Security of the website

For the version of 30 December 2026. Looked through and attacked by the project itself. **Nobody outside has reviewed it.**

## What could go wrong at all

It is a folder of finished files. No server program, database, accounts, visitors' texts, cookies, counting, or services of others. So the usual ways in do not exist. What is left:

| Danger | What stops it | Tested |
|---|---|---|
| Foreign script on a page (XSS) | The rule of every page starts with `default-src 'none'` and runs only files of this site; nothing written inside a page runs. Everything from a document is escaped; HTML inside Markdown is dropped | every page in Chrome; tests of the generator |
| Script typed into the search, or put into its address (`/search?q=...`) | The search writes text, never HTML, and takes at most 2,000 letters from the address | `<img src=x onerror=...>`, `<b>`, signs that turn text around, 5,000 letters |
| A dangerous link inside an app | A link takes `https:`, `http:`, `mailto:` and places on the same site. Anything else with a `:`, a `\\` or a `//` at the start is no link | seven tricks, such as `javascript:` with a line break |
| An open redirect | All redirects have fixed targets on this site; none takes anything from the address | every rule followed, with the programs of both services |
| A program in the playground | Runs as SoftReed in WebAssembly, without files, network, or the page around it. An endless one is ended | tests of the browser engine |
| Something loaded from elsewhere | No foreign address in the rule. Letters, pictures, programs lie in the folder | Chrome counts requests on every page: none to others |
| Shown inside another site to trick a click | `X-Frame-Options: SAMEORIGIN` and `frame-ancestors 'self'`. Only the playground page frames another page of this site | headers, read by the programs of both services |
| Files guessed as something else | `nosniff` | the same |
| Addresses given away | `no-referrer`; links to others only where they are named | the same |
| What people search for | stays in the browser; no request is made for it | Chrome: no address with a searched word |
| A changed download | There is none yet. With `release=FOLDER` every file is compared with `SHA256SUMS.txt` before it is offered, and its sum is shown | damaged file ends the build |
| Keys in the folder | None are needed. Searched for by pattern | no finding |
| A foreign package with a hole | The generator uses no package. `reed` itself: `cargo audit` | none known |
| Files of the workshop in the folder | The folder is emptied before each run. The packer refuses source maps, settings, databases, scripts and archives | every zip, unpacked |
| Somebody reads along | Both services give HTTPS; `Strict-Transport-Security` tells browsers to stay with it | the header; not on a real address |

## The rule of each kind of page

| Pages | Rule |
|---|---|
| Documents, start, search, download | `default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src blob:; connect-src 'self'`, own style, pictures, letters. One form, which can only lead to this site |
| Playground page | the same, and one frame of this site |
| `/apps/...`: the playground itself, examples | no connection to anywhere. `script-src 'unsafe-inline' 'wasm-unsafe-eval' blob:`, because each is one file |

**What changed with this version:** until now the documents had no script at all. The search on every page needs one. It is made by `reed build --part`, comes from this site, and the rule allows nothing else. The structured data for search engines stands in a `script` element, but is text: a browser does not run it.

## Not tested

- **On a real Netlify or Vercel address.** Their own programs were asked for every address here; nobody has looked at the answer of a real server.
- In Firefox and Safari. Everything ran in Chrome.
- With a real screen reader. The accessibility rules are checked by a program (axe), which finds only a part of the problems.
- By somebody from outside.

## What is weaker than it could be

- **The rules for scripts are in the page, not in a header.** Browsers follow both. A header could not be as strict, because the apps need another rule.
- **The apps need `'unsafe-inline'`.** They never write text as HTML, but a mistake in the browser part of SoftReed would not be caught by a second wall there. The rule does not let them send anything away.
- **The playground is on the same address** as the documents. There is nothing to take there: no cookies, no accounts. If the site gets accounts one day, the playground must move to an address of its own first.
- **Whoever has your Netlify or Vercel account has the site.** Use two-factor sign-in.
- **A sum on the same site proves that a file arrived whole, not who made it.** For that a signature is needed ([options](../docs/adr/0034-trust.md)).
- Reports go to [the Security tab of the repository](https://github.com/abdulre334/softreed/security/advisories/new); `/.well-known/security.txt` says so.
