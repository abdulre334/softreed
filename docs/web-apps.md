# Build browser applications

With `std.web` you write an app for the browser in SoftReed: the state, the screen and what happens on a click. `reed build` turns it into one HTML file that opens with a double click and works on any web host. You need no JavaScript and no framework; the look is ordinary CSS.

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
| Text | `heading subheading text note alert link link_to stat nothing cell list` |
| Pictures | `image` |
| Layout | `page column row grid card`, and for your own design `screen header navigation content footer box` |
| Controls | `button button_as field number_field date_field secret_field text_area checkbox choice form tabs file_field` |
| Data | `table bars line_chart` |
| Drawing | `canvas` with `Shape.Rect Shape.Line Shape.Circle` |
| On any part | `.class(name)`, `.error(message)`, `.described(text)`, `.on_key(message)`; on a canvas also `.on_point(message)` |
| Keeping data | `save load` |
| Addresses, servers, time | `launch step step_with go back segments fetch post_json send stream after copy save_file` |

Details are in the [library reference](library.md#stdweb). Screens are functions, so your own components are just functions that return a `web.Node`.

**Several screens:** keep the name of the screen in the state and choose with `match`; `examples/web/expenses.reed` shows this with `web.tabs`. With `web.launch` each screen can have its own address.

**Testing:** `update` is an ordinary function. Test it with `reed test`, no browser needed. With `web.launch` the new state is in `.state`: `assert_eq(update(s, Msg.Add).state.count, 1)`.

**Where SoftReed ends:** the program decides what is on the screen, what happens and what is saved. The page itself is HTML, CSS and WebAssembly: `reed build` makes the HTML, a small script draws the screen, and the look is CSS that you may write yourself.

## Keys, drawing by hand, the clipboard

```reed web
import std.web

struct State {
    x: Int
    dots: List[web.Shape]
    note: Str
}

enum Msg {
    Path(Str)
    Key(Str, Bool)
    Draw(Int, Int, Bool)
    Copy
    Copied(Bool)
}

fn view(s: State) -> web.Node[Msg] {
    web.page("Draw", [
        web.canvas("Your drawing", 300, 150, s.dots.concat([web.Shape.Rect(s.x, 140, 20, 10, "#0b5cff")])).on_point(Msg.Draw),
        web.button("Copy the number of dots", Msg.Copy),
        web.text(s.note)
    ]).on_key(Msg.Key)
}

fn update(old: State, msg: Msg) -> web.Step[State, Msg] {
    var s = old
    match msg {
        Msg.Path(_) => ()
        // `true` when the key goes down, `false` when it comes up.
        Msg.Key("ArrowLeft", true) => s.x -= 10
        Msg.Key("ArrowRight", true) => s.x += 10
        Msg.Key(_, _) => ()
        Msg.Draw(x, y, _) => s.dots.push(web.Shape.Circle(x, y, 3, "#e4572e"))
        Msg.Copy => return web.step_with(s, [web.copy("{s.dots.len()} dots", Msg.Copied)])
        Msg.Copied(done) => s.note = if done { "Copied." } else { "The browser refused. Dots: {s.dots.len()}" }
    }
    web.step(s)
}

fn main() { web.launch(web.step(State { x: 0, dots: [], note: "" }), view, update, Msg.Path) }
```

Keys that are typed into a field, and shortcuts like Ctrl+C, do not reach the app. For a game, remember which keys are down and move with `web.after`. Phones have no keys, so offer buttons too.

## Your own look

Put CSS into the file with the same name as your program: `shop.css` next to `shop.reed`, or `src/style.css` in a project. `.class("name")` gives a part a class. Everything the app shows is inside `.reed-app`, and its colors are variables you can change:

```text
.reed-app { --main: #8a2be2; --paper: #fff; }
.reed-app .price { font-size: 2rem; transition: color .3s; }
```

A part keeps its element when the screen changes, so CSS transitions and animations work when you change a class.

Text is set in IBM Plex Sans and code in IBM Plex Mono; both are inside the page. For another typeface set `--font`, or `font-family` on `.reed-app`. Letters they do not have, such as Urdu, come from the system.

Pictures and fonts go into the folder `assets`, next to `src` or next to a single file. `reed build` puts them inside the page: `web.image("assets/logo.svg", "Our logo")`, or `url(assets/font.woff2)` in the CSS. `assets/icon.svg` becomes the icon of the browser tab.

## Addresses, servers and time

`web.launch` is `web.run` for apps that need more than clicks. `update` then returns a **step**: the new state, and what the page must do next. Each job sends a message when it is done.

```reed web
import std.web

struct State {
    path: Str
    quote: Str
}

enum Msg {
    Path(Str)
    Load
    Loaded(Result[web.Answer])
    Forget
}

fn update(old: State, msg: Msg) -> web.Step[State, Msg] {
    var s = old
    match msg {
        Msg.Path(path) => s.path = path
        Msg.Load => {
            s.quote = "one moment..."
            return web.step_with(s, [web.fetch("https://api.example.com/quote", Msg.Loaded)])
        }
        Msg.Loaded(ok(answer)) if answer.is_ok() => {
            s.quote = answer.body
            // After ten seconds it disappears again.
            return web.step_with(s, [web.after(10000, Msg.Forget)])
        }
        Msg.Loaded(ok(answer)) => s.quote = "the server answered with status {answer.status}"
        Msg.Loaded(err(e)) => s.quote = e.message
        Msg.Forget => s.quote = ""
    }
    web.step(s)
}

fn view(s: State) -> web.Node[Msg] {
    let menu = web.navigation([web.link_to("Home", "/"), web.link_to("About", "/about")])
    match web.segments(s.path) {
        parts if parts == ["about"] => web.page("About", [menu, web.text("Made with SoftReed.")])
        _ => web.page("Home", [menu, web.button("Get a quote", Msg.Load), web.text(s.quote)])
    }
}

fn main() { web.launch(web.step(State { path: "/", quote: "" }), view, update, Msg.Path) }
```

- **Addresses** look like `page.html#/about`. `Msg.Path` arrives at the start and whenever the address changes, also through the back and forward buttons. `web.go("/about")` opens one from `update`.
- **Servers** must be named when you build: `reed build --allow-net=api.example.com app.reed`, or `allow = ["net=api.example.com"]` in `reed.toml`. `net=self` is the server the page came from; then `web.fetch("/api/items", ...)` works. The browser enforces the list. The other server must also allow your page (CORS), unless it is the same one.
- An answer such as 404 is an `Answer`; `err` means that no answer came in 30 seconds.

`examples/portfolio` shows addresses and design, `examples/weather` a public service, `examples/notes` a page with its own server.

### Pages beside your app

`web.link("Prices", "prices.html")` leads to another page of the same site and stays in the tab. An address with `https:`, `http:` or `mailto:` opens a new tab. Anything else that contains a `:` is no link, so `javascript:` cannot sneak in.

An app can be opened with a question in its address, like `search.html?q=tea`. `web.parameter` reads it. The text may come from anybody, like the text of a field.

```reed web
import std.web

enum Msg {
    Start
    Ask(Str)
}

fn view(question: Str) -> web.Node[Msg] {
    web.page("Search", [
        web.field("Search", question, Msg.Ask).with_cursor(),
        web.link("All prices", "prices.html")
    ])
}

fn update(old: Str, msg: Msg) -> web.Step[Str, Msg] {
    match msg {
        Msg.Start => web.step_with(old, [web.parameter("q", Msg.Ask)])
        Msg.Ask(text) => web.step(text)
    }
}

fn main() { web.launch(web.step(""), view, update, fn(_) { Msg.Start }) }
```

`.with_cursor()` puts the cursor into the field when it appears. Use it only where the field is what people came for.

### An app inside a page that you have

Not every page should be an app. A shop, a document or a blog is better as ordinary HTML, with an app in one place: a search, a calculator, a form.

```text
reed build --part --out=site/parts search.reed
```

makes three files: `search.js`, the program, and the machine of SoftReed. Say where the app belongs, and load the first file; it finds the other two:

```html
<div data-reed-part="search">What people see before, or without JavaScript</div>
<script src="/parts/search.js" defer></script>
```

- **It looks like your page.** The CSS of the page applies to the app; a style beside the program is not used.
- **Load it only when needed** with `data-start="use"`: then nothing but the first 3 KB is loaded before somebody points at the place, enters it, or opens the `popover` around it. What was typed into a field there before is not lost.
- **`data-keys`** lets `/` and Ctrl+K open that popover.
- **Several apps share one machine.** It is a file of 1.2 MB, less than half of it on the way, and its name changes with its contents, so a browser may keep it for ever.
- **While it works** the place has `data-state`: `loading`, `ready`, or `failed`. If it fails, what was there before stays.
- The page must come from a server; a file that you open with a double click cannot load others. A Content-Security-Policy needs `script-src 'self' 'wasm-unsafe-eval'; worker-src blob:; connect-src 'self'`.
- The address belongs to the page, so `web.link_to` and `web.go` do nothing here. `web.parameter` works.

The search of this website is such a part. For a list of results there are two more helpers: `.with_arrows()` on the box around a field and its results lets the arrow keys walk through them and Enter open the first, and `.announced()` on a line such as "12 places" lets screen readers say it when it changes. `web.link_around` makes one link of a title and the text below it.

## Answers piece by piece, files

```reed web
import std.json
import std.web

struct State {
    text: Str
    note: Str
}

enum Msg {
    Path(Str)
    Ask
    Part(Str)
    Done(Result[web.Answer])
    Open(Str, Result[Str])
    Save
}

fn update(old: State, msg: Msg) -> web.Step[State, Msg] {
    var s = old
    match msg {
        Msg.Path(_) => ()
        Msg.Ask => {
            s.text = ""
            return web.step_with(s, [web.stream("/api/ask", json.of(["question": "Why?"]), Msg.Part, Msg.Done)])
        }
        // Each new piece of the answer, as soon as it is there.
        Msg.Part(more) => s.text += more
        Msg.Done(ok(answer)) => s.note = if answer.is_ok() { "Finished." } else { answer.body }
        Msg.Done(err(e)) => s.note = e.message
        Msg.Open(name, ok(text)) => {
            s.text = text
            s.note = name
        }
        Msg.Open(name, err(e)) => s.note = "{name}: {e.message}"
        Msg.Save => return web.step_with(s, [web.save_file("text.txt", s.text)])
    }
    web.step(s)
}

fn view(s: State) -> web.Node[Msg] {
    web.page("Text", [
        web.button("Ask", Msg.Ask),
        web.file_field("Open a file", ".txt,.md", Msg.Open),
        web.button("Save", Msg.Save),
        web.text(s.text),
        web.note(s.note)
    ])
}

fn main() { web.launch(web.step(State { text: "", note: "" }), view, update, Msg.Path) }
```

- `web.stream` needs the same permission as `web.fetch`. The [backend guide](backend.md#answers-that-come-piece-by-piece) has the other side.
- `web.file_field` reads text files up to 20 MB. The file goes to your program, not to a server. `".txt,.md"` only helps to choose; check what comes.
- `web.save_file` makes a download. Characters that file names cannot have are replaced.

## Logins and passwords

`secret_field` hides what is typed. **That does not make a login safe.** Everything in a browser app can be read and changed by the person using it, including a check like "is the password right". Real accounts need a server that keeps password hashes and makes the decision. SoftReed can write that server too: see the [backend guide](backend.md#accounts) and `examples/notes`.

`web.save` is not secret either: anybody who uses the same browser can read it.

## Limits

- A page is about 1.7 MB, because it contains the SoftReed compiler and VM. Your source code is inside the page and can be read.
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
