# Is 0.1.0 ready?

**Not yet.** State of 30 December 2026. The first public version will be 0.1.0 ([why](../versions.md)); the builds 0.2.0 and 1.0.0-rc.1 to rc.9 were internal. A line is only *passed* if it was really run, for this version, on that system. What was run: [test report](test-report.md).

## What must be done before it is published

| | What | Who | State |
|---|---|---|---|
| B1 | The Windows check on a real Windows, without FAILED or BLOCKED | owner | **done on 30 December**, Windows 11, 40 of 41. The one failure was the look of the installer, corrected since (W1, W2) |
| B2 | CI green at GitHub on Windows and Linux | needs a private repository and the owner's yes | never run |
| B3 | The workflow *Release files*: installer on a fresh Windows, packages on Ubuntu, Debian, Fedora, Rocky | the same | never run |
| B4 | The name: a search in trademark registers, and a decision | owner | never done |
| B5 | A public place for sources, files and private reports about security. `SECURITY.md` and the download page wait for it | owner | open |
| B6 | Every failure from B1 to B3 is corrected and has a test, or is a written limitation that loses no data and opens no permission | project | open |
| B7 | The release itself ([how](releasing.md)): the documents stop saying *not released yet*, everything is built once more from that commit | project, after the owner's yes | open |

## Decisions of the owner that do not hold it back

| | What | Without it |
|---|---|---|
| D1 | Independent security review | the pages say: *not reviewed* |
| D2 | Signed files | Windows warns, and some computers refuse ([options](../adr/0034-trust.md)) |
| D3 | macOS | no package |
| D4 | Real ARM | the ARM packages stay *tested in an emulator* |

What comes before 1.0 is in the [roadmap](../roadmap.md#before-10).

## Found on the owner's Windows, 30 December 2026: to correct before the release

| | What | State |
|---|---|---|
| W1 | Installer, first and last page: the green picture is too wide on this screen and covers the first letters of every line ("nstall SoftReed", "oftReed is installed") | corrected: narrower picture, seen at 100, 150 and 200% under Wine; a test measures it |
| W2 | Installer, last page: the line "The same is true for VS Code; start it again" is cut off by the box *Open the documents* | corrected: shorter text; a test counts the lines |

Good news from the same run: Windows did not block the installer, and 0.1.0 went over 1.0.0-rc.3.
