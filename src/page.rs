//! Makes single .html files: an app, or the playground. Everything is inside the file, so
//! it opens with a double click and can be put on any web host.
use softreed::natives::Names;
use softreed::web::json_text;

const WASM: &[u8] = include_bytes!("../web/reed.wasm");
const RUNTIME: &str = include_str!("../web/runtime.js");
const CSS: &str = include_str!("../web/app.css");
/// IBM Plex, unchanged, for text and code: (family, weight, file). See brand/README.md.
const FONTS: &[(&str, u32, &[u8])] = &[
    ("IBM Plex Sans", 400, include_bytes!("../web/fonts/sans-400.woff2")),
    ("IBM Plex Sans", 600, include_bytes!("../web/fonts/sans-600.woff2")),
    ("IBM Plex Mono", 400, include_bytes!("../web/fonts/mono-400.woff2")),
    ("IBM Plex Mono", 600, include_bytes!("../web/fonts/mono-600.woff2")),
];
const FONT_LICENSE: &str = include_str!("../web/fonts/LICENSE.txt");
const APP: &str = include_str!("../web/app.html");
const PART: &str = include_str!("../web/part.js");
const PART_CODE: &str = include_str!("../web/part-code.js");
const PLAYGROUND: &str = include_str!("../web/playground.html");
const EXAMPLES: &[(&str, &str)] = &[
    ("Hello", include_str!("../examples/hello.reed")),
    ("Tour of the language", include_str!("../examples/tour.reed")),
    ("Sales report (JSON)", include_str!("../examples/report.reed")),
    ("App: calculator", include_str!("../examples/web/calculator.reed")),
    ("App: expense dashboard", include_str!("../examples/web/expenses.reed")),
    ("App: registration form", include_str!("../examples/web/signup_form.reed")),
];

fn base64(data: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            out.push(if i <= c.len() { SET[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

fn object(pairs: &[(&str, String)]) -> String {
    let mut out = String::from("{");
    for (i, (k, v)) in pairs.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json_text(k, &mut out);
        out.push(':');
        out += v;
    }
    out + "}"
}

fn quoted(s: &str) -> String {
    let mut out = String::new();
    json_text(s, &mut out);
    out
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub struct App<'a> {
    pub title: &'a str,
    /// File name of the program, its text and that of its modules
    pub name: &'a str,
    pub text: &'a str,
    pub modules: &'a [(String, String)],
    pub css: String,
    /// (path as the program writes it, contents)
    pub assets: Vec<(String, Vec<u8>)>,
    pub net: Names,
}

fn kind(path: &str) -> Option<&'static str> {
    Some(match path.rsplit('.').next()?.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        _ => return None,
    })
}

/// Is this name safe inside the security rule of the page?
fn host(n: &str) -> bool {
    !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric() || b".-:".contains(&b))
}

/// The program with all it needs, as JSON, and the rule for its connections.
fn program(a: App) -> Result<(String, String), String> {
    let App { title, name, text, modules, mut css, assets, net } = a;
    let keep = title;
    let (net, connect) = match &net {
        Names::None => (vec![], "'none'".to_string()),
        Names::All => (vec!["*".to_string()], "'self' https: http:".to_string()),
        Names::Only(v) => {
            if let Some(n) = v.iter().find(|n| !host(n)) {
                return Err(format!("`{n}` is not a host name"));
            }
            let rule = |n: &String| if n == "self" { "'self'".to_string() } else { format!("https://{n} http://{n}") };
            (v.clone(), v.iter().map(rule).collect::<Vec<_>>().join(" "))
        }
    };
    let mut pictures = vec![];
    for (path, data) in &assets {
        let Some(k) = kind(path) else { continue };
        let address = format!("data:{k};base64,{}", base64(data));
        for quote in ["", "\"", "'"] {
            css = css.replace(&format!("url({quote}{path}{quote})"), &format!("url(\"{address}\")"));
        }
        if k.starts_with("image") {
            pictures.push((path.as_str(), quoted(&address)));
        }
    }
    let net: Vec<String> = net.iter().map(|n| quoted(n)).collect();
    let modules: Vec<(&str, String)> = modules.iter().map(|(n, t)| (n.as_str(), quoted(t))).collect();
    let data = object(&[
        ("name", quoted(name)),
        ("text", quoted(text)),
        ("modules", object(&modules)),
        ("keep", quoted(&format!("softreed:app:{keep}:"))),
        ("style", quoted(&css)),
        ("assets", object(&pictures)),
        ("net", format!("[{}]", net.join(","))),
    ]);
    Ok((data, connect))
}

pub fn app(a: App) -> Result<String, String> {
    let title = escape_html(a.title);
    let (data, connect) = program(a)?;
    Ok(shell(&connect).replace("@@TITLE@@", &title).replace("@@WASM@@", &base64(WASM)).replace("@@APP@@", &base64(data.as_bytes())))
}

/// An app for a place inside a page that is there already: the file that the page names, the
/// program, and the machine. The last two carry a sum in their names, so a browser may keep
/// them for ever.
pub fn part(a: App) -> Result<Vec<(String, Vec<u8>)>, String> {
    let name = a.title.to_string();
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)) {
        return Err(format!("`{name}` cannot be the name of a part; use letters, digits, `-` and `_`"));
    }
    let (data, _) = program(a)?;
    let mark = |d: &[u8]| {
        use sha2::Digest;
        sha2::Sha256::digest(d).iter().take(6).map(|b| format!("{b:02x}")).collect::<String>()
    };
    // JSON is JavaScript, except for two signs that end a line in old browsers.
    let data = data.replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
    // Closed off, because a page may have several parts, and each brings these names.
    let code = format!("(() => {{\n{RUNTIME}{}}})();\n", PART_CODE.replace("@@NAME@@", &name).replace("@@APP@@", &data));
    let (code_file, engine) = (format!("{name}-{}.js", mark(code.as_bytes())), format!("reed-{}.wasm", mark(WASM)));
    let start = PART.replace("@@NAME@@", &name).replace("@@CODE@@", &code_file).replace("@@ENGINE@@", &engine);
    Ok(vec![(format!("{name}.js"), start.into_bytes()), (code_file, code.into_bytes()), (engine, WASM.to_vec())])
}

/// The style of every page. The licence of the fonts asks to travel with them.
fn css() -> String {
    let mut out = format!("/* {} */\n", FONT_LICENSE.trim());
    for (family, weight, data) in FONTS {
        out += &format!(
            "@font-face {{ font-family: \"{family}\"; font-weight: {weight}; src: url(data:font/woff2;base64,{}) format(\"woff2\"); }}\n",
            base64(data)
        );
    }
    out + CSS
}

fn shell(connect: &str) -> String {
    APP.replace("@@CONNECT@@", connect).replace("@@CSS@@", &css()).replace("@@RUNTIME@@", RUNTIME)
}

pub fn playground() -> String {
    let examples: Vec<(&str, String)> = EXAMPLES.iter().map(|(n, t)| (*n, quoted(t))).collect();
    PLAYGROUND
        .replace("@@ICON@@", &base64(include_bytes!("../brand/favicon.svg")))
        .replace("@@CSS@@", &css())
        .replace("@@RUNTIME@@", RUNTIME)
        .replace("\"@@WASM@@\"", &format!("\"{}\"", base64(WASM)))
        .replace("\"@@TEMPLATE@@\"", &format!("\"{}\"", base64(shell("'none'").as_bytes())))
        .replace("\"@@EXAMPLES@@\"", &format!("\"{}\"", base64(object(&examples).as_bytes())))
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_matches_the_standard() {
        for (a, b) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] {
            assert_eq!(super::base64(a.as_bytes()), b);
        }
    }
}
