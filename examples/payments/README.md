# Northlight Studio

A small shop that sells four services at a fixed price and takes payments with **Stripe Checkout, in test mode only**. All logic is written in SoftReed; there is no JavaScript in the pages. It was built to find weaknesses in SoftReed and in itself: [REPORT.md](REPORT.md).

**It is not ready for real money.** It refuses live keys on purpose. What is missing stands in the report.

## Try it without Stripe

Two terminals, SoftReed 0.1.0 from 30 December 2026 or later:

```
reed run --allow-serve --allow-read=data --allow-write=data --allow-net=localhost fake/stripe.reed
```

Copy `.env.example` to `.env`, take the lines for the pretended Stripe, and:

```
reed run --allow-net=127.0.0.1
```

Open http://localhost:8080, make an account, buy something, press **Pay**. The pretended Stripe follows the public documents for the few calls that the shop makes. It is not the real one.

## With Stripe in test mode

[STRIPE-KEYS.md](STRIPE-KEYS.md) says which key is needed, what it may do, and where to put it.

## How it works

| File | |
|---|---|
| `src/main.reed` | start; the server and the worker beside it |
| `src/shop.reed` | addresses, the guard before every form, buying, messages from Stripe |
| `src/worker.reed` | asks Stripe about every message and about orders of which nothing was heard |
| `src/store.reed` | orders, history, deliveries; rules for money are in the database itself |
| `src/stripe.reed` | the two calls to Stripe, and the signature of its messages |
| `src/accounts.reed` | passwords, sessions, the proof in the forms |
| `src/pages.reed`, `src/html.reed` | pages; every text is escaped at one place |
| `src/config.reed` | settings; refuses what is unsafe |

An order becomes paid in one way only: the worker asks Stripe about the session, and the answer has the right order, amount, currency and mode. What a browser or a message says never does it.

## Administration

`reed run admin you@example.org` lets an account that exists see all orders. There is no way to do that over the web.

## On a server

Put a proxy with HTTPS before it (the shop listens only on 127.0.0.1), set `BASE_URL=https://...` and `BEHIND_PROXY=1`. The proxy must **set or extend** `X-Forwarded-For`, and limit the requests of each visitor. Keep `.env` and `data/` readable for one user only, and copy `data/shop.db` with `sqlite3 data/shop.db ".backup copy.db"`.

## Tests

```
reed test src/store.reed        the same for accounts, config, html, pages, stripe
python3 tests/shop.py           a customer, from the outside
python3 tests/attacks.py        143 attacks on 25 surfaces
python3 tests/manual.py         cases that need more thought
python3 tests/fuzz.py 6000 3000 40 1
python3 tests/official.py DIR   against Stripe's own library; DIR has `npm i stripe typescript @types/node`
```

They start their own shop and pretended Stripe in a temporary folder, on this computer, and touch nothing else. They run on Linux.
