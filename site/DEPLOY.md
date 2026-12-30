# Put the website online

Two zips: one for Netlify, one for Vercel. **Do not unpack them:** `index.html` lies at the top of each, where both services look for it. They are finished: no build, no Node.js, no settings, and free on both services. You need only one of them.

## 1. First on a test address

**Netlify:** open [app.netlify.com/drop](https://app.netlify.com/drop) and drop the Netlify zip on it. That makes a **new** site with an address of its own. Your live site is not touched.

**Or Vercel:** open [vercel.com/drop](https://vercel.com/drop) and drop the Vercel zip on it.

Every page names `https://softreed.netlify.app` as its real address, so search engines do not take the test for a second website.

## 2. Look at it, five minutes

- [ ] Open `/docs/types`. The address stays like that, also after reloading
- [ ] Open `/docs/types.html`. The address changes to `/docs/types`
- [ ] Press `/`, type `maps`, arrow down, Enter
- [ ] The same on your phone: *Search*, *Menu*, and once with the dark setting
- [ ] *Playground*: change the program and press *Run*
- [ ] An address that does not exist shows the page for it
- [ ] [securityheaders.com](https://securityheaders.com): enter the test address

## 3. Replace the live site, when you want to

**Netlify:** open your live site, *Deploys*, and drop the same zip there. **Back:** choose the earlier deploy, *Publish deploy*.

**Vercel:** each drop makes a new project. For the same address again use its command in the unpacked zip: `npx vercel --prod`.

Old addresses, such as `/docs/index.html` or `/SECURITY.html`, lead to the new ones.

**Another address than `softreed.netlify.app`?** Then the site must be made again, because previews, sitemap and `canonical` name it: `reed run base=https://NAME.vercel.app`.

## 4. Tell the search engines, if you like

In [Google Search Console](https://search.google.com/search-console) add the address and hand in `/sitemap.xml`. [Bing](https://www.bing.com/webmasters) has the same. Nobody can promise when or where a page appears.

## Make the zips again

```text
cd site
reed run
python3 ../packaging/site.py out ../dist
```

`reed run preview` instead makes a site that asks search engines to leave it out completely. `site.py` unpacks each zip again and stops if the start page is not at the top, a link leads nowhere, or a file of the workshop slipped in.
