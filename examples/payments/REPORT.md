# Security report: a payment shop in SoftReed

30 December 2026. Shop `softreed-pay` 0.1.0, SoftReed 0.1.0 (build before and after the corrections). Stripe **test mode only**.

## The short version

- The shop works from the first page to the receipt, in Chrome, against a **pretended Stripe** that follows the public documents. **It has not run against the real Stripe yet.** No key existed for it, and none was asked for in the chat. [How to add one safely](STRIPE-KEYS.md).
- 166 attacks and probes were tried, and random input on top. **16 weaknesses** were found: **10 in SoftReed itself, 6 in the shop**. One is of high severity: SoftReed could lose data and say that all was well.
- All 16 are corrected at their cause, and each original attack was repeated and no longer works.
- **It is not ready for real money**, and these results do not say that it is completely secure. They say what was tried. Nobody independent has looked at it.

## Architecture

```
browser ──form──> guard ──> shop ──────────> SQLite <────── worker
                (origin, proof,  │  order first,   ▲            │ asks what is true
                 session, limits)│  then Stripe    │            ▼
                                 └────────────> Stripe API <────┘
Stripe ──signed message──> /webhook/stripe ──> kept, answered 200
```

- **The browser decides nothing about money.** It says *what* and *how many*. Price, amount and currency come from the database. The page behind the payment only shows what the database says.
- **A message decides nothing either.** It is a hint to ask. An order becomes paid only when Stripe itself, asked by the server, names the right order, amount, currency and mode.
- **Each payment counts once.** One order for one form, one session for one order (idempotency key), one delivery for one order (primary key), one state after the other (allowed steps only).
- **Nothing is forgotten.** Messages wait in the database. Orders of which nothing is heard are asked about every minute.
- The rules for money are also in the database: positive amounts, `amount = unit * quantity`, a history that cannot be changed.
- Pages have no JavaScript, and the browser is told to run none.

## What of SoftReed was used

Server, cookies, forms, files, HTTP client with TLS, SQLite with migrations and transactions, Argon2id, HMAC-SHA256, random tokens, JSON, tasks (`race`, `shared`), log, environment and `.env`, permissions in `reed.toml`, packages of one project, tests, formatter, linter, `reed build`. All logic of the shop **and** of the pretended Stripe is SoftReed. Python is used only for the tests from outside, because attacks should not depend on what they attack.

**One thing was missing** and was added to SoftReed: a server with other work beside it. Without it there is no worker, and a shop would have to work on messages while Stripe waits.

## Stripe

| | |
|---|---|
| Way of paying | Checkout, on the page of Stripe. Card data never reaches the shop |
| Version of the API | `2026-12-16.endive`, sent with every request |
| Making a payment | `POST /v1/checkout/sessions`, key `order-<number>` for idempotency, expires after an hour |
| Asking | `GET /v1/checkout/sessions/<id>` with payment and charge |
| Messages | completed, async succeeded and failed, expired, refunded, dispute opened and closed |
| Signature | HMAC-SHA256 over time and raw body, 5 minutes, several secrets possible, compared in constant time |
| Checked against | Stripe's own Node library 23.4.0: a signature it makes is accepted; fields, events and states have its types |

That check found a mistake before any attack: the field `payment_method_types` no longer exists in this version (now `allowed_payment_method_types`). The first real payment would have failed.

## Weaknesses in SoftReed

Severity: **High** is loss of data or money without a special situation of the attacker or a second fault; **Medium** needs a condition, or stops the service; **Low** is a step for something else.

| | What | Severity and why | Evidence before | Cause and correction | Afterwards |
|---|---|---|---|---|---|
| S1 | A `COMMIT` that fails leaves the transaction open | **High.** Everything written later on that worker says `ok` and is lost. Stripe would hear 200 and not send again | "a write that says it worked: true, in the file afterwards: []" | `transaction` returned the error without `ROLLBACK` | both rows in the file |
| S2 | A transaction that one request forgot goes on into others | **Medium.** The same loss, but needs a mistake in the app | 8 later writes, 4 said `ok`, 0 in the file | the server only cleaned up after a panic | 8 of 8 |
| S3 | A commit is not on the disk when it returns | **Medium.** Needs a power failure in the wrong moment | 8 forced writes for 100 commits | `synchronous=NORMAL`; now `FULL` | 109; costs 0.13 ms instead of 0.01 ms |
| S4 | Other users of the computer can read a new database | **Medium.** Needs an account there. Addresses and password hashes | mode 0644 | file made with the usual rights; now 0600 | 0600 |
| S5 | `https` may lead to `http` | **Medium.** Needs a bad redirect. Secrets in clear text | body and `x-api-key` received | now refused | refused |
| S6 | Own headers follow to another address | **Medium.** As above | `x-api-key` received there | list of bad headers; now a list of harmless ones | not received. The body of a 307 goes along on purpose, see below |
| S7 | Passwords without a limit at the same time | **Medium.** Anybody can use up the memory | 64 at once: 1,225 MB | 19 MB each; now one for each core | 86 MB |
| S8 | Control characters in the log | **Low.** Can hide lines from whoever reads | `ESC[2K` in the output | only line breaks were escaped | `\x1b[2K` |
| S9 | `reed build` makes a page from a server | **Low.** Its text is public if somebody uploads that. No keys inside | page of 1.9 MB with the text | now refused with advice | no page |
| S10 | Example `notes`: login limit | **Medium.** People copy examples | 41 passwords tried at a limit of 10 | counted after the check; now before | 10 |

Each has a regression test in SoftReed; for S5 it is the script `tests/attack/outside.py`, because it needs a certificate. For S10 the parallel case is `evidence/scripts/notes.py`.

**The shop itself** did not follow redirects, so S5 and S6 could not have hurt it.

## Weaknesses in the shop

| | What | Severity and why | Evidence before | Correction | Afterwards |
|---|---|---|---|---|---|
| A1 | An old answer of Stripe overtakes a new one | **Medium.** Needs two questions at once. A disputed order became paid again and showed its code | "disputed", then "paid" | an answer counts only if no other was taken over meanwhile, else ask again | stays disputed |
| A2 | A slow Stripe stops the shop | **Medium.** 50 orders at once, and nobody gets a page | 6.5 s for the first page | 12 may wait, the worker does the rest | below 1 s |
| A3 | Behind a proxy all visitors share the limit of one address | **Medium.** 150 slow visitors shut out all | 5 of 5 got 429 | own limits with `BEHIND_PROXY=1` | 5 of 5 pages |
| A4 | An open page makes us ask Stripe again and again | **Low.** Can use up Stripe's limit | 11 questions in 40 s, not all for this order; 6 counted exactly | four extra questions in ten minutes | 5 or fewer |
| A5 | Refused logins still write into the database | **Low.** The file grows | 480 rows for 400 tries | the limit for the address comes first | 130 or fewer |
| A6 | A `javascript:` address from the database becomes a link | **Low.** Needs access to the database; the browser would not run it | link in the page | only addresses of Stripe | no link |

Each stays in `tests/attacks.py` or `tests/manual.py` as a test.

## The 25 surfaces

143 attacks. `evidence/attacks-before.json` and `attacks-after.json` have each one with what came back.

| Surface | Result at the first version | Now |
|---|---|---|
| Authentication, authorization, IDOR | held | held |
| SQL injection, XSS, CSRF, SSRF | held, except A6 | held |
| Amount manipulation, fake confirmation | held | held |
| Webhook forgery, replay, duplicates, races | held | held |
| Session fixation and hijacking, cookies | held | held |
| Secrets, configuration, error handling | held | held |
| API abuse | A4 | held |
| Rate limits | held; A5 by hand | held |
| Database access | S4 | held |
| Resource exhaustion | S7, A2; A3 by hand | held |
| Malicious input and files | held. The shop takes no files | held |
| Dependencies | the shop has none. SoftReed: 120 crates, none in 1,709 known problems | the same |
| Concurrent payments, killed three times in the middle | held: every payment found again | held |

## Random input

| | How many | Result |
|---|---|---|
| Damaged requests on raw connections | 18,000 | no 500, no panic, server alive |
| Messages with a true signature and random content, or a damaged signature | 9,000 | none with a damaged signature got in; a paid order stayed as it was |
| Random walks: pay, refund, dispute, lost and repeated messages in any order | 100 | each ended as the pretended Stripe says, each delivery at most once |

**Can these tests fail?** Eleven mistakes were put into the shop on purpose, such as no signature check or no comparison of the amount. Ten were noticed at once. The eleventh showed that a test was too weak; it was made stricter and notices it now. `evidence/mutants.txt`.

Some of my own checks were wrong at first. They were corrected, not removed: the answers 411 and 431 are refusals too, questions about other orders do not count for A4, a time was measured too early, and thirty clicks may also hear "too many". A first idea, that `+1` as a number must be refused, was dropped: it means one and costs what one costs.

## All tests at the end

| | |
|---|---|
| Shop: unit tests in SoftReed | 19 passed |
| Shop: customer from outside | 31 passed |
| Shop: attacks; by hand | 143 of 143 held; 7 of 7 held |
| Against Stripe's library | 6 passed |
| SoftReed: own tests | 138 passed (7 new), library 49, examples 19 |
| Chrome | the whole way of a customer, light, dark and phone |
| Windows program, under Wine | the way of a customer, 30 of 31. The one: my test ends the shop with a Linux signal, which Windows does not have |
| Linux program of the package | the way of a customer, 31 of 31 |

## What remains

1. **Never run against the real Stripe.** The pretended one was written from the same documents as the shop, so a wrong reading could be in both.
2. **Addresses are not confirmed by email**, and there is no way to get back into an account with a forgotten password. Registration tells whether an address has an account.
3. **No second factor**, also not for the administration.
4. **Refunds and disputes are known only from messages.** If all repetitions of Stripe are lost, a paid order is not asked about again by itself; the administration can ask.
5. **One computer, one file.** No second server, no automatic copy, the database is not encrypted.
6. **Nobody is woken up.** Problems are in the log and on the page of the administration.
7. A flood from many addresses needs something in front of the shop.
8. SoftReed is young, and its HTTP server is its own. No independent review of either.
9. `+1` and `01` count as 1. Harmless here: one costs what one costs.
10. The body of a 307 redirect goes along to the new address, as in browsers. The shop follows none.

## Not tested

Real Stripe and real networks; a real proxy with HTTPS; real power failure (only the forced writes were counted); real Windows with this shop, macOS; Firefox and Safari; a screen reader; days of continuous work; more than some hundred visitors at once; receipts by email, taxes and law, because the shop has none of it.

## Before real money

1. Run it with a Stripe test key, with all cases of the key guide (`STRIPE-KEYS.md`), for some weeks.
2. Let somebody independent test the shop **and** SoftReed's server, TLS use and SQLite use.
3. Confirm addresses by email, reset passwords, second factor for the administration.
4. A proxy with HTTPS and limits, automatic copies that somebody has restored once, alarms.
5. Ask about paid orders once a day, and compare all with Stripe's own list.
6. Ask somebody who knows about taxes, terms and privacy where you sell, and fill in Stripe's PCI form.
7. Only then allow live keys, which means changing `src/config.reed` on purpose.

If you need real money soon, use a finished shop. This one was made to test a language.
