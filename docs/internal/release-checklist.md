# The gates of 0.1.0

State of 1 January 2027. A line is only *passed* if it was really run, for these sources, on that system.

| | Gate | State |
|---|---|---|
| B1 | A person checks a real Windows | **passed on 30 December 2026**, Windows 11, 40 of 41. The one failure was the look of the installer; it was corrected, and the owner saw the corrected one on the same computer. The released files are a later build |
| B2 | CI at GitHub | **passed**: the complete suite on Windows Server, Ubuntu and macOS, Chrome on Windows and Ubuntu, the website |
| B3 | *Release files* at GitHub | **passed**: installer with upgrade, back and forward on Windows Server; packages on Ubuntu 20.04 and 24.04, Debian 12 and 13, Fedora, Rocky Linux 8; the archive on macOS |
| B4 | The name | **searched**, nothing found in the United States; no legal clearance ([what was searched](name-search.md)) |
| B5 | A place for private reports | **there**: the Security tab of the repository, `security.txt` |
| B6 | What GitHub found is corrected | **done**, see below |
| B7 | No open problem that loses data or opens a permission | **none known** |
| B8 | No keys or private data in any commit | **none found** in 1,200 files of all commits |

## Found by running at GitHub for the first time

| | What | Correction |
|---|---|---|
| G1 | On a slow computer the first letters typed into the search of the website were lost | corrected in `reed build --part`, with a test |
| G2 | New Fedora refuses packages without a signature | the guide says what to do, and the workflow tries that command |
| G3 | `reed build` took a page that only *speaks* about servers for a server | looks at real imports now, with a test |
| G4 | The linker of Microsoft left out the mark with the version, so packaging stopped | corrected |
| G5 | Three mistakes in the workflows themselves: which Chrome, `su` in the image of Fedora, `unzip` on Windows | corrected |

## Open, and said on the pages

Nobody independent has reviewed the security. Files are not signed. Windows 10, Macs with Intel, real ARM Linux, Firefox and Safari: never tried. One person has used it by hand.
