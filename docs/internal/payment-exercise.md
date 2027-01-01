# The payment exercise, 30 December 2026

To find weaknesses that small examples do not show, a shop with accounts, orders and Stripe Checkout was written in SoftReed and then attacked: 143 attacks on 25 surfaces, 7 cases by hand, 16 probes of the runtime and the library, 18,000 damaged requests, 9,000 random messages and 100 random walks. The shop is in [`examples/payments`](../../examples/payments), with the [full report](../../examples/payments/REPORT.md) and all evidence. It ran only against a pretended Stripe.

## What was wrong in SoftReed 0.1.0

| | Weakness | Severity | Seen before | Now | Test |
|---|---|---|---|---|---|
| 1 | If `COMMIT` failed, `transaction` left the transaction open | High | a later write said `ok` and was not in the file | rolled back, the next writes stay | `a_failed_commit_leaves_nothing_open` |
| 2 | A transaction that a request forgot went on into the next requests | Medium | 8 later writes: some said `ok`, 0 rows in the file | it ends with its request; 8 rows | `a_forgotten_transaction_ends_with_its_request` |
| 3 | A commit was not on the disk when it returned | Medium | 8 forced writes for 100 commits | 109 | `a_failed_commit_leaves_nothing_open` (setting) |
| 4 | Every user of the computer could read a new database | Medium | 0644 | 0600 | the same |
| 5 | Redirects from `https` to `http` were followed | Medium | body and `x-api-key` in clear text | refused | `tests/attack/outside.py`, needs a certificate |
| 6 | Redirects took headers like `x-api-key` to other addresses | Medium | received there | only harmless ones | `a_redirect_takes_no_secrets_along` |
| 7 | No limit for passwords at the same time | Medium | 64 at once: 1,225 MB | 86 MB | `passwords_wait_for_their_turn` |
| 8 | `std.log` wrote control characters | Low | could clear lines of the terminal | written as `\x1b` | `text_from_outside_cannot_forge_the_log` |
| 9 | `reed build` made a page from a server | Low | the whole text of the server inside | refused with advice | `a_server_does_not_become_a_page` |
| 10 | `examples/notes`: login limit | Medium | 41 of 60 passwords tried at a limit of 10 | 10 | `guessing passwords is slowed down`, and by hand |

Missing, and added because the shop could not do without: a server beside other work (`a_server_runs_beside_other_work`).

## What stays as it is, on purpose

- The body of a 307 or 308 goes to the new address, as in browsers and `curl`. `redirects = 0` stops it. Only hosts of `--allow-net` can be reached in any case.
- `"+1".to_int()` and `"01".to_int()` are 1.
- 64 workers. A service that waits for a slow one must limit how many wait ([how](../backend.md#limits)).
