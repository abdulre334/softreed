# Which Stripe access the shop needs, and how to give it safely

**Never send a key to anybody: not in a chat, not to me, not in an email, not in a screenshot.** The shop reads the keys from a file on your own computer. You make that file; nobody else needs to see it.

## What is needed

| | What | Starts with | What it can do |
|---|---|---|---|
| 1 | A **restricted** test key | `rk_test_` | only what you tick below |
| 2 | The **secret of the webhook** | `whsec_` | proves that a message is from Stripe |

Not needed: your Stripe password, a live key, a publishable key, card or bank data, a verified business. A free account with a sandbox is enough. The shop stops at the start if it finds a live key.

## 1. The restricted key

1. Open https://dashboard.stripe.com and choose your **sandbox** (test mode).
2. Go to https://dashboard.stripe.com/apikeys and make a new key with **custom permissions**.
3. Give it these rights and leave everything else at **None**:

| Resource | Right | Why |
|---|---|---|
| Checkout Sessions | Write | makes the payment page and asks what became of it |
| PaymentIntents | Read | was it paid? |
| Charges | Read | was it paid back, or disputed? |

It cannot pay money out, pay money back, or read your list of customers. The names in the dashboard can differ a little. If one right is missing, the shop writes `status 403` to its output.

## 2. The secret of the webhook

Stripe cannot reach your computer, so its own small program brings the messages: https://docs.stripe.com/stripe-cli

```
stripe login
stripe listen --all-snapshot --forward-to localhost:8080/webhook/stripe
```

It shows a secret that begins with `whsec_`. Leave this window open.

## 3. Put both into `.env`

In the folder of the shop, copy `.env.example` to `.env` and write:

```
STRIPE_SECRET_KEY=rk_test_...
STRIPE_WEBHOOK_SECRET=whsec_...
BASE_URL=http://localhost:8080
PORT=8080
```

`.env` is in `.gitignore`, so Git leaves it out. The shop never shows the keys, not in pages, not in its output, not in an error.

Then: `reed run`, open http://localhost:8080, buy something, and pay with Stripe's test card `4242 4242 4242 4242`, any date in the future, any three digits.

## 4. What to send back

Only this, and it holds no secret: does the order become **Paid**, and the lines that `reed run` printed. Look over them first, as with everything that you send.

Try also: leave the payment page with the arrow; the card `4000 0000 0000 0002` (is refused); a refund of the whole amount in the dashboard (the order must become **Refunded**).

## If a key was seen by somebody

On the same page of the dashboard, delete it or roll it, and make a new one. It takes a minute, and nothing in the shop has to change except `.env`.
