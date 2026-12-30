# Commands

`reed help` prints the short form. In a project (a folder with `reed.toml`) most commands need no file name.

## Every day

| | |
|---|---|
| `reed new NAME` | a new project; [kinds](#kinds-of-projects) |
| `reed run [FILE] [ARGUMENTS]` | run the project, or one file. `--allow-...` before the file gives [permissions](security-model.md) |
| `reed check [FILE or FOLDER]` | find mistakes without running |
| `reed test [FILE or FOLDER]` | run the tests; `--only="name"` just one |
| `reed fmt [FILE or FOLDER]` | format; `--check` only reports |
| `reed lint [FILE or FOLDER]` | look for risks and leftovers |
| `reed repl` | try code line by line |

## Finished programs

| | |
|---|---|
| `reed build [FILE]` | a page for the browser. `--out=FILE`, `--allow-net=HOST` |
| `reed build --part [FILE]` | an app for a [place inside a page](web-apps.md#an-app-inside-a-page-that-you-have) that you have. `--out=FOLDER` |
| `reed build --exe [FILE]` | one program that runs without `reed`, for the system you are on |
| `reed doc [FILE]` | documentation from comments. `--std`: of the library |
| `reed playground` | a page to write and run code in the browser |

## Packages

| | |
|---|---|
| `reed add ADDRESS` | use a package from Git or a folder. `--at=1.2.0`, `--as=NAME` |
| `reed remove NAME` | stop using it |
| `reed fetch` | get the packages that `reed.toml` names |
| `reed update [NAME]` | newer versions of packages |
| `reed clean` | remove downloaded packages and the finished page |

## SoftReed itself

| | |
|---|---|
| `reed version` | which one is this |
| `reed doctor` | look for problems of the installation and the project |
| `reed upgrade` | [versions of SoftReed](install.md#a-new-version): `FOLDER`, `ADDRESS`, `--back`, `--to=VERSION`, `--check`, `--preview`, `--yes` |
| `reed vscode` | install the extension for VS Code. `--out=FILE` writes it |
| `reed lsp`, `reed dap` | language server and debugger, for editors |

## Kinds of projects

| | You get | First step |
|---|---|---|
| `reed new x` | the smallest program, with a module and a test | `reed run` |
| `--cli` | a tool with arguments, errors and tests | `reed run count README.md` |
| `--lib` | a package for other projects, with tests from outside | `reed test` |
| `--web` | an app in the browser with its own style | `reed build` |
| `--api` | a web service with a database | `reed run` |
| `--full` | page, server, database and accounts | see its README |
| `--ai` | a chat with an AI service; the key stays on the server | see its README |
| `--files` | reads many CSV files, writes a report | `reed run shops report.md` |

All of them have tests; for a project that is only tests, start with `--lib`. The last three are the examples of this repository, so they are tested with every change.

## What a command returns

`0`: fine. `1`: something was found or failed. `2`: the command was not understood. `101`: your program panicked. `exit(n)` in a program gives `n`.
