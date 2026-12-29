# 37. The website is written in SoftReed
**Status:** accepted. Replaces the generator in Python that made the site of rc.7

**Decision.** `site/` is a SoftReed project of its own. `reed run` in it reads the documents of this repository and writes `site/out`: finished pages for any web server.

| Part | What it is |
|---|---|
| `src/markdown.reed` | reads Markdown; HTML inside a document is dropped, never passed on |
| `src/highlight.reed` | colors SoftReed code and messages of the compiler |
| `src/layout.reed` | head, menu, list of documents, foot |
| `src/home.reed`, `src/examples.reed` | start page, gallery |
| `src/main.reed` | puts it together and checks every link inside the site; a broken one ends the build |
| `search/app.reed` | the search, an app made with `std.web` |
| `assets/site.css` | the look |

**Why finished pages, not one large app.** A document should open at once, on a slow phone, for a search engine, and with scripts switched off. An app of `std.web` is one file of about 2 MB. So the documents have **no script at all**, and only the search, the playground and three examples are apps.

**What is not SoftReed.** HTML and CSS are what a browser reads. The apps bring the machine of SoftReed as WebAssembly and 400 lines of JavaScript that connect it to the page; both belong to `reed build` and are the same for everybody. Tests of the finished site use Python and Chrome, like those of `reed build`.

**What the site shows of the compiler is real.** The output of the program and the three messages on the start page come from `reed`, which the generator starts. If a message changes so that the text next to it would be wrong, the build stops. The bars are read from [benchmarks.md](../benchmarks.md).

**What SoftReed could not do for it.** Each of these is a wish for a later version, not hidden by another language:

- `std.web` has no link to another page of the same site: only full addresses, always in a new tab. The search therefore opens results in a new tab, and writes them as `https:docs/spec.html`, which browsers read as "next to this page".
- An app cannot read `?q=...` in its address, so the documents have a link to the search and no search field.
- An app cannot put the cursor into a field when it starts.
- `reed run` in a project takes no arguments that begin with `--`, so the options of the generator are words like `local`.
- `reed playground` always writes `playground.html` into the present folder.

**Security.** Every document has the rule `default-src 'none'` and allows only its own style, pictures and letters: no script, no frame, no form, nothing from elsewhere. `_headers` (Netlify) and `vercel.json` (Vercel) add `nosniff`, no frames, no referrer, no camera or microphone. The apps need `'unsafe-inline'` for their one file ([why](../security-model.md#in-a-browser)). There are no visitors' texts, no forms, no cookies and no counting on the site.
