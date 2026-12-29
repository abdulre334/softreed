# 30. Desktop windows and phone apps
**Status:** looked into, **not built**

**Today.** A SoftReed app can run as a page in the browser, also on a phone, and as one program file with a terminal. That is not a desktop or phone app: no icon, no window of its own, no store.

**Ways to a window**

| Way | Size | Work | Judgement |
|---|---|---|---|
| The browser part of the system (WebView2 on Windows, WebKit on macOS and Linux) through the crate `wry` | +2 to 5 MB | weeks | `std.web` could be used as it is. **First choice** |
| Electron | +100 MB or more | weeks | Too heavy for a small language |
| Our own drawing (`egui`, `iced`) | +5 to 15 MB | months | A second set of parts for screens; weak for screen readers and Urdu |
| The parts of each system | small | a year or more for each | Best feeling, far too much for one maintainer |

**Ways to a phone**

| Way | Judgement |
|---|---|
| A page that can be put on the home screen (manifest, service worker) | Small step, works on both systems, no store. **First** |
| The same page inside an app made with Capacitor or Tauri | Needs Android Studio, a Mac for iPhones, and paid accounts for the stores |
| Native code for ARM | Needs [native code](0031-native-and-async.md) first |

**Why not now.** `wry` needs libraries on Linux and brings more than a hundred crates, and nobody here can test on real Windows or macOS. A window that was only tried on Linux would be a promise without proof.

**What would change this:** somebody who tests on Windows, and one real app that needs a window.
