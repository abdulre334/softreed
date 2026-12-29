# Put the website online

Free on both services; no account is needed for anything else. **Try it on a test address first.** The live site stays as it is until you change it yourself.

You have two folders: `test` is for the test address and tells search engines to leave it out. `live` is for everybody. Apart from that they are the same. Both are finished: no build, no Node.js, no settings.

## 1. Test address

**Netlify, about a minute.** Open [app.netlify.com/drop](https://app.netlify.com/drop) and drop the folder `test` on it. You get a new address. This makes a **new** site and does not touch the old one. Never drop `test` on the *Deploys* page of the live site.

**Or Vercel.** With Node.js, in a terminal in the folder `test`:

```text
npm i -g vercel
vercel
```

Answer: *Link to existing project?* **No**. Framework: **Other**. Build command and output folder: leave them empty. It shows a preview address.

## 2. Look at it, five minutes

- [ ] The start page on your phone, and once with the dark setting of the phone
- [ ] *All documents*, opened and closed
- [ ] Search: type `maps`, open a result
- [ ] *Try it*: change the program and press *Run*
- [ ] One example app
- [ ] [securityheaders.com](https://securityheaders.com): enter the test address. It should show `nosniff`, `Referrer-Policy`, `Permissions-Policy`

## 3. Replace the live site, when you say so

**Netlify.** Open your live site, *Deploys*, and drop the folder `live` there.

**Vercel.** In the folder `live`: `vercel --prod`. The addresses in previews and in the sitemap belong to the Netlify site; for another address make the folder again: `reed run base=https://NAME.vercel.app`.

**Back:** Netlify: *Deploys*, choose the earlier one, *Publish deploy*. Vercel: *Deployments*, the earlier one, *Promote to Production*.

## What sets what

| File in the folder | For |
|---|---|
| `_headers` | Netlify: security headers, how long letters are kept |
| `vercel.json` | Vercel: the same |
| `404.html` | both, by themselves |

## Make the folders again

```text
cd site
reed run preview      then rename out to test
reed run              then rename out to live
```
