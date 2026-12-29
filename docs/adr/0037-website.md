# 37. The website is written in SoftReed
**Status:** accepted. Replaces the generator in Python that made the site of rc.7

**Decision.** `site/` is a SoftReed project of its own. `reed run` in it reads the documents of this repository and writes `site/out`: finished pages for any web server.

| Part | What it is |
|---|---|
| `src/markdown.reed` | reads Markdown; HTML inside a document is dropped, never passed on |
| `src/highlight.reed` | colors SoftReed code and messages of the compiler |
| `src/layout.reed` | head, menu, list of documents, foot |
| `src/reeds.reed` | draws the picture of the start page |
| `src/home.reed`, `src/examples.reed` | start page, gallery |
| `src/main.reed` | puts it together and checks every link inside the site; a broken one ends the build |
| `search/app.reed` | the search, an app made with `std.web` |
| `assets/site.css` | the look |

**Why finished pages, not one large app.** A document should open at once, on a slow phone, for a search engine, and with scripts switched off. An app of `std.web` is one file of about 2 MB. So the documents have **no script at all**, and only the search, the playground and three examples are apps.

**What is not SoftReed.** HTML and CSS are what a browser reads. The apps bring the machine of SoftReed as WebAssembly and 400 lines of JavaScript that connect it to the page; both belong to `reed build` and are the same for everybody. Tests of the finished site, and the pictures of the three apps, use Python and Chrome, like the tests of `reed build`.

**What the site shows of the compiler is real.** The output of the program and the three messages on the start page come from `reed`, which the generator starts. If a message changes so that the text next to it would be wrong, the build stops. The bars are read from [benchmarks.md](../benchmarks.md).

## The look

Studied before the second version, in December 2026: rust-lang.org, go.dev and swift.org. What they do well, and what became of it here:

| | What works there | Here |
|---|---|---|
| Rust | its name, one sentence, one button; whole bands of one color | one sentence and two buttons; sky, water and paper as bands |
| Go | the playground on the site itself; one menu with everything | the playground inside the site; one panel with all documents |
| Swift | a picture that belongs to nobody else; each claim next to real code | the reeds; programs with their real output |
| All three | what you can build comes early | four programs to choose from |

What they have and we do not show, because we do not have it: companies, stories, numbers of users.

**The reeds are data.** Each reed is a module of the standard library, as high as the module is large, with one blade for each function, and a link to its description. `src/reeds.reed` draws them from `docs/library.md`. A new function changes the picture.

**Letters.** Alegreya Sans ExtraBold for headlines: its strokes follow a broad pen, and a reed pen is what the language is named after. IBM Plex for everything that is read, because the logo comes from it.

**Four words for the state of things**, the same everywhere: available, experimental, planned, not supported ([list](../features.md)).

**Without a script:** the panel of documents is `popover`, the choices on the start page are radio buttons, both parts of HTML. Colors follow the setting of the system. A switch on the page would need a script to remember it, so there is none.

**What SoftReed could not do for it.** Each of these is a wish for a later version, not hidden by another language:

- `std.web` has no link to another page of the same site: only full addresses, always in a new tab. The search therefore opens results in a new tab, and writes them as `https:docs/spec.html`, which browsers read as "next to this page".
- An app cannot read `?q=...` in its address, so the documents have a link to the search and no search field.
- An app cannot put the cursor into a field when it starts.
- `reed run` in a project takes no arguments that begin with `--`, so the options of the generator are words like `local`.
- `reed playground` cannot be given a program to begin with, so the examples cannot be opened in it, and it always writes `playground.html` into the present folder.

**Security.** Every document has the rule `default-src 'none'` and allows only its own style, pictures and letters: no script, no form, nothing from elsewhere. One page, the playground, may show another page of this site in a frame. `_headers` (Netlify) and `vercel.json` (Vercel) add `nosniff`, no frames on other sites, no referrer, no camera or microphone. The apps need `'unsafe-inline'` for their one file ([why](../security-model.md#in-a-browser)). There are no visitors' texts, no forms, no cookies and no counting on the site.
