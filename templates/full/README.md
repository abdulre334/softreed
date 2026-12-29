# NAME

A page, a server and a database: people make an account and keep notes that only they can read.

```text
reed build web/app.reed --allow-net=self --out=public/index.html
reed run
```

Then open http://127.0.0.1:8080. Build again after each change in `web/`, start again after each change in `src/`.

| File | What it does |
|---|---|
| `src/main.reed` | starts the server |
| `src/api.reed` | accounts, notes, all checks, and the tests |
| `web/app.reed` | the page |
| `data/` | the database; Git leaves it out |

Before other people use it: put a server with HTTPS in front, set `SECURE=1`, and let somebody who knows about security read `src/api.reed`. Nobody outside the SoftReed project has reviewed it.
