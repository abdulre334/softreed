# VS Code

## Install

1. [Install SoftReed](install.md).
2. In a terminal: `reed vscode`
3. Close VS Code completely and open it again.

The extension is inside `reed`, so it always belongs to your version and needs no internet and no marketplace. After an upgrade run `reed vscode` once more. `reed doctor` tells you if the two do not fit.

## What it does

| | |
|---|---|
| Mistakes while you type | underlined, with the help that `reed check` gives |
| Completion | functions, fields and modules with their documentation |
| Hold the mouse over a name | its type and what it does |
| **F12**, **Shift+F12**, **F2** | go to where it is defined, find all uses, rename everywhere |
| Format when saving | the same as `reed fmt` |
| *Run* and *Debug* at the top | the file, or the project it belongs to |
| **F5** | the [debugger](tools.md#in-vs-code): breakpoints, steps, all values, tasks as threads |
| The flask on the left | all tests, one click for each |

## Settings

None are needed. `softreed.path` names another `reed`, if you have several.

## If something is wrong

- **"reed was not found":** close VS Code completely; a window that was open before the installation does not know the new `Path`.
- **Colors but no errors:** run `reed doctor` in the terminal of VS Code.
- **Another editor:** every editor that speaks the language server protocol can start `reed lsp`, and `reed dap` for debugging.

Tested with VS Code 1.117 in a browser on Linux. On Windows the extension has been used by one person; the debugger has not been tried there yet.
