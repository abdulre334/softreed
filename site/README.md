# The website of SoftReed

A SoftReed program that makes the site. [Why and how](../docs/adr/0037-website.md).

```text
cd site
reed run                               the site, in the folder out
reed run local                         the same, for looking at it at home
reed run base=https://example.org      with another address in previews and the sitemap
reed run preview                       for a test address: tells search engines to leave it out
reed run release=../dist/rc8             also offers the files of a release; put them into this repository first
reed test                              tests of the generator
```

To look at it at home: `reed run local`, then `python -m http.server 8000 --directory out`, and open http://localhost:8000.

## Change something

| | Where |
|---|---|
| A document | `docs/*.md`, then `reed run` |
| The menu | `groups()` in `src/layout.reed` |
| The start page | `src/home.reed`, and the program in `content/minutes.reed` |
| An example in the gallery | `all()` in `src/examples.reed` |
| Colors, letters, distances | `assets/site.css` |

A link that leads nowhere stops the build and is named.

## Put it online

First on a test address, then for everybody: [step by step](DEPLOY.md). What protects it, and what does not: [security](SECURITY.md).
