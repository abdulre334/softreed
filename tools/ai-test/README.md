# Can an AI assistant write SoftReed?

**Nobody has run this with ChatGPT, Gemini or Claude yet. There are no results, and no claim.** The kit itself was tested with answers written by the project, right and wrong ones.

## What it finds out

| Prompt | Question |
|---|---|
| `t7` | Does the assistant know what SoftReed is, or does it invent something? |
| `t1`, `t4` | Does it understand the syntax: functions, text, enums, `match`? |
| `t2`, `t3` | Does it write correct programs: errors, collections, all cases? |
| `t5`, `t6` | Does it use the real library: JSON, server, database? |
| `t8` | Can it build a whole app for the browser? |

## One round, about ten minutes for each assistant

1. Open a **new** chat, without memory or projects. Attach `AI_CONTEXT.md`.
2. Paste the text of `prompts/t1.txt`. Save the whole first answer as `answers/NAME/with/t1-1.reed`, for example `answers/chatgpt-5/with/t1-1.reed`. Correct nothing.
3. The same with `t2` to `t8`, each in a new chat. `t7` is saved as `t7-1.txt`.
4. Double-click `grade.cmd`. On Linux: `reed run --allow-read=. --allow-write=. --allow-run=reed grade.reed`. It writes `RESULTS.md`.
5. If a program did not compile, paste the message of the compiler into the same chat **once**, and save the new answer as `t1-1b.reed`. Grade again.

**For a number that means something:** three tries each (`t1-1`, `t1-2`, `t1-3`), because answers differ, and the same round without the attachment in `answers/NAME/without/`. Only the difference shows what the file is worth. Note the exact model and the date in the name of the folder.

`t8` also leaves `run/app.html`. Open it: can you add, mark and remove something?

## Fair and safe

- The assistant does not see the tests before it answers.
- The answers run with permission for the folder `run` alone: no other files, no network. An answer that tries more fails.
- The grader decides, not a feeling: `reed check`, then the tests in `tests`.
- When you publish a result, publish the folder `answers` with it.
