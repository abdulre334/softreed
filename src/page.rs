//! Makes single .html files: an app, or the playground. Everything is inside the file, so
//! it opens with a double click and can be put on any web host.
use softreed::web::json_text;

const WASM: &[u8] = include_bytes!("../web/reed.wasm");
const RUNTIME: &str = include_str!("../web/runtime.js");
const CSS: &str = include_str!("../web/app.css");
const APP: &str = include_str!("../web/app.html");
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

/// `keep` separates the saved data of apps that share one address.
pub fn app(title: &str, name: &str, text: &str, modules: &[(String, String)], keep: &str) -> String {
    let modules: Vec<(&str, String)> = modules.iter().map(|(n, t)| (n.as_str(), quoted(t))).collect();
    let data = object(&[
        ("name", quoted(name)),
        ("text", quoted(text)),
        ("modules", object(&modules)),
        ("keep", quoted(&format!("softreed:app:{keep}:"))),
    ]);
    shell().replace("@@TITLE@@", &escape_html(title)).replace("@@WASM@@", &base64(WASM)).replace("@@APP@@", &base64(data.as_bytes()))
}

fn shell() -> String {
    APP.replace("@@CSS@@", CSS).replace("@@RUNTIME@@", RUNTIME)
}

pub fn playground() -> String {
    let examples: Vec<(&str, String)> = EXAMPLES.iter().map(|(n, t)| (*n, quoted(t))).collect();
    PLAYGROUND
        .replace("@@CSS@@", CSS)
        .replace("@@RUNTIME@@", RUNTIME)
        .replace("\"@@WASM@@\"", &format!("\"{}\"", base64(WASM)))
        .replace("\"@@TEMPLATE@@\"", &format!("\"{}\"", base64(shell().as_bytes())))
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
