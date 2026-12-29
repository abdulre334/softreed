# The website of SoftReed

A SoftReed program that makes the site. [Why and how](../docs/adr/0037-website.md).

```text
cd site
reed run                               the site, in the folder out
reed run local                         the same, for looking at it at home
reed run base=https://example.org      with another address in previews and the sitemap
reed run release=../../rc8             also offers the files of a release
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

**Netlify, by hand.** Open your site, *Deploys*, and drop the folder `out` on the page. The file `_headers` inside it sets the security headers. An older deploy can be brought back there with *Publish deploy*.

**Vercel.** Install its command once with `npm i -g vercel`, then in the folder `out`: `vercel` for a preview, `vercel --prod` for everybody. When it asks for a framework choose *Other*; there is no build step. `vercel.json` sets the headers. Give the new address to the generator first: `reed run base=https://NAME.vercel.app`.

Look at a preview before you replace a site that others use.
