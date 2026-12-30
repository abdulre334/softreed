# The private repository

Everything is prepared and nothing is pushed. No workflow has run at GitHub yet, so no result is claimed for it.

## The owner's part

1. On github.com: **New repository**. A name, such as `softreed`. **Private**. No README, no `.gitignore`, no license: it must be empty.
2. *Settings, Billing, Budgets*: set a budget of 0 for Actions with **Stop usage when budget limit is reached**, so that nothing can cost money.
3. Tell the project `owner/repo` and that it may push there. No password, token or key belongs in a message.

## The push

Before it: `gh repo view OWNER/REPO --json visibility,isEmpty` must say `PRIVATE` and `true`. Otherwise stop.

```text
git remote add origin https://github.com/OWNER/REPO.git
git push origin main
git push origin --tags
```

Whoever pushes from their own computer starts from the bundle: `git clone softreed-main.bundle softreed`, then `git remote set-url origin https://github.com/OWNER/REPO.git` in it and the two pushes. Git opens the browser to sign in. Nothing is forced, and no history is rewritten.

## The runs

| Workflow | Starts | Does |
|---|---|---|
| **CI** | with every push to `main` | Windows and Linux: compiler, meter, library, examples, lint, format, documents, VS Code extension, load. Chrome on both. The website: its tests, all links, every page in Chrome with an accessibility check. The browser engine again from its source. Known problems of dependencies |
| **CI** by hand | *Actions, CI, Run workflow* | the same, with macOS |
| **Release files** | only by hand | builds all programs, makes the packages, verifies them, and installs them: Windows with the last internal build upgraded, back and forward, Path, portable version and self-check; six Linux systems without a network; macOS |

Neither publishes anything. Files appear under *Artifacts* for people who can see the repository, for one or seven days.

**Cost.** GitHub Free gives private repositories [12 USD of computing a month](https://docs.github.com/en/billing/reference/product-usage-included). At [its prices](https://docs.github.com/en/billing/reference/actions-minute-multipliers), December 2026, we estimate about 1 USD for *CI*, 2 with macOS and 2 for *Release files*. The run itself will tell.

**When a run is red**, that is what it is for. The reason is corrected and gets a test; no step is switched off to make it green.

## Looked through before the push, 29 December 2026

| What | Found |
|---|---|
| Keys, tokens, private keys in every version of every file | none. The two alarms of `detect-secrets` for AWS keys are pieces of a browser engine written as text; the other alarms are test values and alphabets |
| `.env`, databases, certificates, logs in the history | none. `.gitignore` keeps them out, and `make.py` refuses them |
| Names and addresses | the owner's name in the licenses, on purpose. All commits are by `SoftReed <dev@localhost>`: no address of a person. One test has the example path `C:\Users\Hp` |
| Large files | the browser engine, 1.2 MB, and two finished examples, below 1.5 MB. 19 MB altogether |
| Workflows | `actionlint` and `zizmor`: nothing. Only reading rights, no secrets, actions pinned to commits |

Look once more, if anything is added before the push.
