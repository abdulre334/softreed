# Put the website online

Four zips, two for each service. **Do not unpack them:** `index.html` lies at the top of each, where both services look for it.

| Zip | For |
|---|---|
| `...-test-netlify.zip`, `...-test-vercel.zip` | a test address. Search engines are told to leave it out |
| `...-live-netlify.zip`, `...-live-vercel.zip` | everybody |

Apart from that, test and live are the same. They are finished: no build, no Node.js, no settings, and free on both services.

## 1. Test address

**Netlify:** open [app.netlify.com/drop](https://app.netlify.com/drop) and drop `...-test-netlify.zip` on it. That makes a **new** site with a new address.

**Or Vercel:** open [vercel.com/drop](https://vercel.com/drop) and drop `...-test-vercel.zip` on it.

If the address says *Page not found*, you dropped another zip or a folder that contains the zip.

## 2. Look at it, five minutes

- [ ] The start page on your phone, and once with the dark setting of the phone
- [ ] *Menu*, opened and closed
- [ ] Type `maps` into the search at the top, open a result
- [ ] *Playground*: change the program and press *Run*
- [ ] [securityheaders.com](https://securityheaders.com): enter the test address

## 3. Replace the live site, when you want to

**Netlify:** open your live site, *Deploys*, and drop `...-live-netlify.zip` there. **Back:** choose the earlier deploy, *Publish deploy*.

**Vercel:** each drop makes a new project. For the same address again use its command in the unpacked zip: `npx vercel --prod`. The addresses in previews and in the sitemap belong to the Netlify site; for another one make the site again with `reed run base=https://NAME.vercel.app`.

## Make the zips again

```text
cd site
reed run preview
python3 ../packaging/site.py out ../dist test
reed run
python3 ../packaging/site.py out ../dist live
```

`site.py` unpacks each zip again and stops if the start page is not at the top, a link leads nowhere, or a file of the workshop slipped in.
