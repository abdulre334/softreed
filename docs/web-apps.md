# Apps for the browser

**Experimental.** `std.web` works and is tested in Chrome, but its functions may still change.

## Try it without installing anything

Open `playground.html` in Chrome (make it with `reed playground`). Choose an example, press **Run**, change something, run again. *Save* keeps programs in this browser, *Download app* gives you a finished page. Nothing is sent anywhere.

## Your first app

Write this into `counter.reed`:

```reed web
import std.web

enum Msg {
    Add
    Reset
}

fn view(count: Int) -> web.Node[Msg] {
    web.page("Counter", [
        web.heading("Counter"),
        web.stat("Pressed", "{count}"),
        web.row([
            web.button("Add one", Msg.Add),
            web.button_as(web.Look.Quiet, "Reset", Msg.Reset)
        ])
    ])
}

fn update(count: Int, msg: Msg) -> Int {
    match msg {
        Msg.Add => count + 1
        Msg.Reset => 0
    }
}

fn main() { web.run(0, view, update) }
```

```text
reed build counter.reed
```

Open `counter.html` with a double click. To share it, put that one file on any web host, for example Netlify or Vercel. In a project, `reed build` writes `dist/index.html`.

## How it works

1. **State**: one value with everything the app knows. Here an `Int`; usually a struct.
2. **View**: a function from the state to a screen. It never changes anything.
3. **Message**: what can happen, as an enum.
4. **Update**: a function from the old state and a message to the new state.

After each message SoftReed calls `view` again and changes only what is different on the page. You never touch the page yourself.

## Fields

A field shows a text from the state and sends a message with the new text. `Msg.Name` is used as a function that makes the message:

```reed web
import std.web

struct State {
    name: Str
    loud: Bool
}

enum Msg {
    Name(Str)
    Loud(Bool)
}

fn view(s: State) -> web.Node[Msg] {
    let hello = "Hello, {s.name}!"
    web.column([
        web.field("Your name", s.name, Msg.Name),
        web.checkbox("Loud", s.loud, Msg.Loud),
        if s.name == "" { web.note("Who are you?") } else { web.text(if s.loud { hello.upper() } else { hello }) }
    ])
}

fn update(old: State, msg: Msg) -> State {
    var s = old
    match msg {
        Msg.Name(text) => s.name = text
        Msg.Loud(on) => s.loud = on
    }
    s
}

web.run(State { name: "", loud: false }, view, update)
```

## What there is

| For | Functions |
|---|---|
| Text | `heading subheading text note alert link stat nothing cell` |
| Layout | `page column row grid card` |
| Controls | `button button_as field number_field secret_field text_area checkbox choice form tabs` |
| Data | `table bars` |
| Keeping data | `save load` |

Details are in the [library reference](library.md#stdweb). Screens are functions, so your own components are just functions that return a `web.Node`.

**Several screens:** keep the name of the screen in the state and choose with `if` or `match`. `examples/web/expenses.reed` shows this with `web.tabs`.

**Testing:** `update` is an ordinary function. Test it with `reed test`, no browser needed.

## What does not exist yet

Network requests, a separate address for each screen, your own styles, images, drawing, timers, sound, file upload.

## Logins and passwords

`secret_field` hides what is typed. **That does not make a login safe.** Everything in a browser app can be read and changed by the person using it, including a check like "is the password right". Real accounts need a server that keeps password hashes and makes the decision. SoftReed cannot write that server yet, so do not collect real passwords with it.

`web.save` is not secret either: anybody who uses the same browser can read it.

## Limits

- A page is about 1 MB, because it contains the SoftReed compiler and VM. Your source code is inside the page and can be read.
- Saved data: 2 MB for each app. In pages opened by double click, Chrome decides how long it keeps it; clearing browser data deletes it.
- A screen can have 50,000 parts and 100 levels.
- Programs run about half as fast as in the terminal.
- Tested in Google Chrome 159 on Linux. Firefox, Safari and Edge were not tried.

## Which part is which language

| Part | Language |
|---|---|
| Your app; `std.web`; the examples | SoftReed |
| Compiler and VM inside the page (`reed.wasm`) | Rust, built for WebAssembly |
| Drawing elements, reporting clicks, storage (`web/runtime.js`) | JavaScript |
| The playground's editor and menus | JavaScript |
