# The website of SoftReed

A SoftReed program that makes the site. [Why and how](../docs/adr/0037-website.md).

```text
cd site
reed run                               makes the site, in the folder out
reed run --allow-read=out --allow-serve serve.reed
                                       shows it at http://localhost:8000
reed run base=https://example.org      another address in previews and the sitemap
reed run preview                       for a test address: search engines are told to leave it out
reed run release=FOLDER                also offers the files of a release
reed test                              tests of the generator
```

Look at it with `serve.reed`, not with a double click: the addresses have no `.html`, and a server has to know that `/docs/types` is `docs/types.html`.

## Change something

| | Where |
|---|---|
| A document | `docs/*.md`, then `reed run` |
| The menu; titles and descriptions for search engines | `groups()` and `places()` in `src/layout.reed` |
| Start page, learning, download | `src/home.reed` with the programs in `content/one`, `src/learn.reed`, `src/download.reed` |
| An example in the gallery | `all()` in `src/examples.reed` |
| The search | `search/search.reed`; its index is made from the documents |
| Old addresses | `moved()` in `src/main.reed` |
| Colors, letters, distances | `assets/site.css` |

The build stops at a link that leads nowhere or takes a detour, a page without its own title or description, a wrong order of headings, and a picture without a text.

## Put it online

[Step by step](DEPLOY.md). What protects it, and what does not: [security](SECURITY.md).
