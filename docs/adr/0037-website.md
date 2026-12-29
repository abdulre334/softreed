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

**What is not SoftReed.** HTML and CSS are what a browser reads. The apps bring the machine of SoftReed as WebAssembly and 400 lines of JavaScript that connect it to the page; both belong to `reed build` and are the same for everybody. Tests of the finished site, and the pictures of the three apps, use Python and Chrome, like the tests of `reed build`.

**What the site shows of the compiler is real.** The answers of the programs and the three messages on the start page come from `reed`, which the generator starts. If one changes so that the text next to it would be wrong, the build stops. The bars are read from [benchmarks.md](../benchmarks.md).

## The look

This is the third one. The first two were rejected by the owner: too much picture, too little language, and bars for scrolling in most blocks of code.

Studied in December 2026: rust-lang.org, go.dev, swift.org, ziglang.org, kotlinlang.org. What they do well, and what became of it here:

| | What works there | Here |
|---|---|---|
| Rust | its name, one sentence, one button; whole bands of one color | one sentence and one button; green bands for what `reed` does |
| Go | the playground on the site itself | the same, exactly one screen high |
| Swift | each claim next to real code | one function, used in a terminal, a browser and a server, with real answers |
| Zig | code at once, beside the sentence that explains it | code is the picture of the start page. There is no other |
| Kotlin | what you can build comes early | four kinds of programs, each with an honest word about its state |

What they have and we do not show, because we do not have it: companies, stories, numbers of users.

**One shape.** The sign of SoftReed is an r with a bow. Code, buttons and pictures have that bow as one large round corner at the top left, and straight edges elsewhere.

**Bottle green, lilac, white.** Green is the brand. Lilac marks one thing at a time: the button, the page where you are, what was found.

**Letters.** Familjen Grotesk for headlines, Source Sans 3 for reading, Commit Mono for code. All three are free, together 66 KB.

**No sideways scrolling, anywhere.** We measured the second website: 120 blocks of code had a bar at 1440 pixels, 176 at 320, because the column was narrow and lines are up to 150 letters long. Now a long line goes on below, two places further in than it began. The generator gives each line its own box for that. Below 640 pixels each row of a table becomes a block, and each cell carries the name of its column. `tests/browser/site.py` measures every page at eight widths.

**Four words for the state of things**, the same everywhere: available, experimental, planned, not supported ([list](../features.md)).

**Without a script:** the menu of small screens is `popover`, the lists of documents are `details`, the choice on the start page is a group of radio buttons, and the search field is a form that opens `search.html?q=...`. All of these are parts of HTML. Colors follow the setting of the system. A switch on the page would need a script to remember it, so there is none.

**What SoftReed could not do for it.** Three wishes of the second website are part of rc.9 now: links to pages of the same site, reading `?q=...`, and the cursor in a field. Still open, and not hidden by another language:

- Documents have no button to copy code. A button needs a script, and std.web makes whole pages, not parts of one.
- `reed run` in a project takes no arguments that begin with `--`, so the options of the generator are words like `preview`.
- `reed playground` cannot be given a program to begin with, so the examples cannot be opened in it, and it always writes `playground.html` into the present folder.
- Each app brings its own copy of the machine, about 2 MB. They cannot share one.

**Security.** Every document has the rule `default-src 'none'` and allows only its own style, pictures and letters: no script, one form that leads to our own search, nothing from elsewhere. One page, the playground, may show another page of this site in a frame. `_headers` (Netlify) and `vercel.json` (Vercel) add `nosniff`, no frames on other sites, no referrer, no camera or microphone. The apps need `'unsafe-inline'` for their one file ([why](../security-model.md#in-a-browser)). There are no visitors' texts, no cookies and no counting on the site.
