//! Whole-language tests: source text in, output or error message out.
use softreed::diag::Sources;
use softreed::driver::{compile, execute, Root, Unit};
use softreed::natives::{Host, Perms, Program};

struct Out {
    text: String,
    status: i32,
    err: String,
}

fn on_big_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new().stack_size(256 << 20).spawn(f).unwrap().join().unwrap()
}

fn go(text: &str) -> Result<Out, String> {
    let text = text.to_string();
    on_big_stack(move || {
        let mut src = Sources::default();
        let unit = Unit { name: "t.reed", module: "t", text: &text, root: Root::None, mode: Default::default() };
        match compile(&mut src, &unit) {
            Ok((code, _)) => {
                let mut host = Host::new(Perms::default(), vec!["one".into(), "two".into()], false);
                let (status, err) = execute(&Program::new(src, code), &mut host);
                Ok(Out { text: String::from_utf8(host.out).unwrap(), status, err })
            }
            Err(d) => Err(d.iter().filter(|d| !d.warning).map(|d| src.render(d)).collect()),
        }
    })
}

#[track_caller]
fn prints(text: &str, want: &str) {
    match go(text) {
        Ok(o) => {
            assert_eq!(o.text.trim_end(), want.trim(), "\nprogram:\n{text}\nstderr: {}", o.err);
            assert_eq!(o.status, 0, "{}", o.err);
        }
        Err(e) => panic!("does not compile:\n{e}"),
    }
}

#[track_caller]
fn rejects(text: &str, want: &str) {
    match go(text) {
        Ok(_) => panic!("should not compile:\n{text}"),
        Err(e) => assert!(e.contains(want), "expected an error with: {want}\nfound:\n{e}"),
    }
}

#[track_caller]
fn panics(text: &str, want: &str) {
    match go(text) {
        Ok(o) => {
            assert_eq!(o.status, 101, "should panic:\n{text}\noutput: {}", o.text);
            assert!(o.err.contains(want), "expected: {want}\nfound: {}", o.err);
        }
        Err(e) => panic!("does not compile:\n{e}"),
    }
}

// ---- values and operators ----

#[test]
fn empty_programs() {
    for t in ["", "\n\n", "// only a comment", "\u{feff}", "   \t "] {
        assert_eq!(go(t).unwrap().status, 0);
    }
}

#[test]
fn arithmetic() {
    prints("print(1 + 2 * 3 - 4 / 2)", "5");
    prints("print((1 + 2) * 3)", "9");
    prints("print(-7 / 2)\nprint(-7 % 2)\nprint((-7).modulo(2))", "-3\n-1\n1");
    prints("print(1.0 / 4.0)\nprint(5.5 % 2.0)\nprint(-1.5)", "0.25\n1.5\n-1.5");
    prints("print(0xff + 0b101 + 0o17 + 1_000)", "1275");
    prints("print(-9223372036854775808)\nprint(9223372036854775807)", "-9223372036854775808\n9223372036854775807");
    prints("print(1e3)\nprint(2.5e-3)", "1000.0\n0.0025");
    prints("print(2.pow(62))\nprint((-1).pow(1000001))\nprint(0.pow(0))", "4611686018427387904\n-1\n1");
}

#[test]
fn integer_overflow_always_stops() {
    let max = "let m = 9223372036854775807\n";
    let min = "let m = -9223372036854775808\n";
    for e in ["m + 1", "m * 2", "m.pow(2)", "1 + m"] {
        panics(&format!("{max}print({e})"), "does not fit in an Int");
    }
    for e in ["m - 1", "-m", "m / -1", "m.abs()"] {
        panics(&format!("{min}print({e})"), "does not fit in an Int");
    }
    panics("var i = 9223372036854775807\ni += 1", "does not fit");
    prints(&format!("{min}print(m % -1)\nprint(m.wrapping_sub(1))"), "0\n9223372036854775807");
    panics("print(1 / 0)", "division by zero");
    panics("print(1 % 0)", "division by zero");
    prints("print(1.0 / 0.0)\nprint((0.0 / 0.0).is_nan())", "inf\ntrue");
}

#[test]
fn comparison_and_logic() {
    prints("print(1 < 2 and not (2 < 1) or false)", "true");
    prints("print(\"a\" < \"b\")\nprint([1, 2] == [1, 2])\nprint(some(1) == none)", "true\ntrue\nfalse");
    prints("let nan = 0.0 / 0.0\nprint(nan == nan)\nprint([nan] == [nan])", "false\nfalse");
    // The right side runs only if needed.
    prints("fn boom() -> Bool { panic(\"no\") }\nprint(false and boom())\nprint(true or boom())", "false\ntrue");
}

#[test]
fn no_silent_conversions() {
    rejects("print(1 + 2.0)", "expected Int, found Float");
    rejects("print(\"1\" + 2)", "cannot add Str and Int");
    rejects("print(1 == \"1\")", "expected Int, found Str");
    rejects("print(1 == 1.0)", "expected Int, found Float");
    rejects("if 1 { }", "expected Bool, found Int");
    rejects("if \"\" { }", "expected Bool, found Str");
    rejects("print(not 0)", "expected Bool");
    rejects("let x: Float = 1", "write `2.0`");
    rejects("print(true + true)", "does not work on Bool");
    rejects("print([1] == [\"a\"])", "found Str");
    rejects("print(1 < 2 < 3)", "cannot be chained");
}

#[test]
fn strings() {
    prints(
        r#"let n = 3
print("n is {n}, twice {n * 2}, {"in{"ner"}"}")"#,
        "n is 3, twice 6, inner",
    );
    prints(r#"print("tab\there \{x\} \"q\" \u{1F600}")"#, "tab\there {x} \"q\" 😀");
    prints(
        r##"print(r"C:\new\{x}")
print(r#"say "hi""#)"##,
        "C:\\new\\{x}\nsay \"hi\"",
    );
    prints(
        r#"print("héllo".len())
print("héllo".byte_len())
print("héllo".upper())
print("héllo".slice(1, 3))"#,
        "5\n6\nHÉLLO\nél",
    );
    prints(
        r#"print("a,b,,c".split(","))
print("-".join(["x", "y"]))
print("banana".find("nan"))
print("x".find("y"))"#,
        "[\"a\", \"b\", \"\", \"c\"]\nx-y\nsome(2)\nnone",
    );
    prints(
        r#"print("12".to_int())
print("12x".to_int())
print("99999999999999999999".to_int())
print(" 1".to_int())
print("1.5".to_float())"#,
        "some(12)\nnone\nnone\nnone\nsome(1.5)",
    );
    prints("for c in \"añ\" { print(c) }", "a\nñ");
    panics("print(\"abc\".slice(2, 5))", "out of range for length 3");
    panics("print(\"abc\".repeat(-1))", "must not be negative");
    panics("print(\"abc\".repeat(9000000000))", "larger than 1 GB");
    rejects("print(\"abc\"[0])", "cannot be indexed");
}

#[test]
fn values_do_not_share_changes() {
    prints("let a = [1]\nvar b = a\nb.push(2)\nprint(a)\nprint(b)", "[1]\n[1, 2]");
    prints(
        "struct P { l: List[Int] }\nlet p = P { l: [1] }\nvar q = p\nq.l.push(2)\nq.l[0] = 9\nprint(p)\nprint(q)",
        "P { l: [1] }\nP { l: [9, 2] }",
    );
    prints("fn f(x: List[Int]) -> List[Int] {\n var y = x\n y.push(0)\n y\n}\nlet a = [1]\nprint(f(a))\nprint(a)", "[1, 0]\n[1]");
    prints("var xs = [1, 2, 3]\nfor x in xs { xs.push(x) }\nprint(xs)", "[1, 2, 3, 1, 2, 3]");
    prints("var g = [[0, 0], [0, 0]]\ng[1][0] = 5\nvar row = g[1]\nrow[1] = 7\nprint(g)\nprint(row)", "[[0, 0], [5, 0]]\n[5, 7]");
    prints("var n = 1\nlet f = fn() { n }\nn = 2\nprint(f())\nprint(n)", "1\n2");
}

#[test]
fn writing_into_lists_and_adding() {
    // The short instructions for `list[i] = x`, `a += b` and `a += 1` keep every rule.
    prints(
        "fn f() -> List[Int] {\n    var a = [1, 2, 3]\n    let old = a\n    var i = 0\n    while i < a.len() { a[i] = a[i] * 10\n i += 1 }\n    a[1] += i\n    old.concat(a)\n}\nprint(f())",
        "[1, 2, 3, 10, 23, 30]",
    );
    prints("var a = [[1], [2]]\nlet b = a\na[0][0] = 9\na[1] = a[0]\na[1][0] += 1\nprint(\"{a} {b}\")", "[[9], [10]] [[1], [2]]");
    prints("fn f() {\n    var x = 1.5\n    let y = 2.0\n    x += y\n    x += 1.0\n    var s = \"a\"\n    s += \"b\"\n    print(\"{x} {s}\")\n}\nf()", "4.5 ab");
    panics("fn f() {\n    var x = 9223372036854775807\n    x += 1\n}\nf()", "does not fit in an Int");
    panics("fn f() {\n    var x = 9223372036854775807\n    let y = 1\n    x += y\n}\nf()", "does not fit in an Int");
    panics("fn f() {\n    var x = -9223372036854775807\n    x -= 2\n}\nf()", "does not fit in an Int");
    for i in ["-1", "3", "9223372036854775807"] {
        panics(&format!("fn f(i: Int) {{\n    var a = [1, 2, 3]\n    a[i] = 0\n}}\nf({i})"), "out of range for a list of 3 item(s)");
    }
}

#[test]
fn a_method_of_the_value_inside() {
    rejects("fn f(a: Str?) -> Str { a.upper() }", "this may be `none`; use `value ?? fallback`");
    rejects("fn f(a: Result[Str]) -> Str { a.upper() }", "`?` to pass the error on");
}

#[test]
fn mutability_is_visible() {
    rejects("let x = 1\nx = 2", "declare it with `var x = ...`");
    rejects("let x = [1]\nx.push(2)", "cannot call `push` on `x`");
    rejects("fn f(x: Int) { x = 2 }", "parameters do not change");
    rejects("struct S {\n n: Int\n fn f(self) { self.n = 1 }\n}", "`mut self`");
    rejects("var n = 0\nlet f = fn() { n += 1 }", "its own copy");
    rejects("fn f(mut x: Int) { x = 2 }\nvar a = 1\nf(a)", "write `mut` before the argument");
    rejects("fn f(x: Int) { print(x) }\nvar a = 1\nf(mut a)", "remove `mut`");
    rejects("fn f(mut x: Int) { x = 2 }\nf(mut 1)", "store the value in a `var` first");
    rejects("fn f(mut x: Int, mut y: Int) { x = y }\nvar a = 1\nf(mut a, mut a)", "twice in one call");
    rejects("for i in 0..3 { i = 1 }", "does not change");
    rejects("const c = [1]\nc.push(2)", "constants never change");
}

#[test]
fn mut_parameters() {
    prints(
        "fn add(mut xs: List[Int], n: Int) -> Int {\n xs.push(n)\n xs.len()\n}\nvar a = [1]\nprint(add(mut a, 5))\nprint(a)",
        "2\n[1, 5]",
    );
    prints("fn swap(mut a: Int, mut b: Int) {\n let t = a\n a = b\n b = t\n}\nvar x = [1, 2]\nvar y = 9\nswap(mut x[0], mut y)\nprint(x)\nprint(y)", "[9, 2]\n1");
    // Plain arguments are read before the variable is lent.
    prints("var xs = [1, 2]\nxs.push(xs.len())\nxs.insert(xs.len(), xs[0])\nprint(xs)", "[1, 2, 2, 1]");
    // The change survives an early return through `?`.
    prints("fn f(mut n: Int) -> Int? {\n n += 1\n let _x: Int = none?\n some(n)\n}\nvar a = 1\nprint(f(mut a))\nprint(a)", "none\n2");
    prints("struct S {\n n: Int\n fn up(mut self) -> Int {\n self.n += 1\n self.n\n }\n fn twice(mut self) -> Int { self.up() + self.up() }\n}\nvar s = S { n: 0 }\nprint(s.twice())\nprint(s)", "3\nS { n: 2 }");
}

// ---- control flow ----

#[test]
fn control_flow() {
    prints("var i = 0\nwhile true {\n i += 1\n if i == 2 { continue }\n if i > 4 { break }\n print(i)\n}", "1\n3\n4");
    prints("for i in 0..3 { print(i) }\nfor i in 3..0 { print(i) }", "0\n1\n2");
    prints("for i, x in [\"a\", \"b\"] { print(\"{i}{x}\") }", "0a\n1b");
    prints("for k, v in [\"b\": 2, \"a\": 1] { print(\"{k}{v}\") }", "a1\nb2");
    prints("let x = if 1 > 2 { \"a\" } else if 2 > 1 { \"b\" } else { \"c\" }\nprint(x)", "b");
    prints("let x = { let a = 2\n a * a }\nprint(x)", "4");
    prints("if true { print(1) }\nelse { print(2) }", "1");
    rejects("break", "only allowed inside a loop");
    rejects("for x in 5 { }", "write a range");
    rejects("for k in [1: 2] { print(k) }", "`for key, value in map`");
    rejects("let x = if true { 1 }", "gives no value");
    rejects("let x: Int = if true { 1 }", "needs an `else`");
    rejects("let x = if true { 1 } else { \"a\" }", "expected Int, found Str");
}

#[test]
fn leaving_an_expression_early_keeps_the_stack_clean() {
    prints("fn add(a: Int, b: Int, c: Int) -> Int { a + b + c }\nvar out: List[Int] = []\nfor i in 0..6 {\n out.push(add(100, 10, if i % 2 == 0 { continue } else if i == 5 { break } else { i }))\n}\nprint(out)", "[111, 113]");
    prints("fn f(xs: List[Int]) -> Int {\n for x in xs {\n  let y = [1, 2, if x > 1 { return x } else { 0 }]\n  print(y)\n }\n 0\n}\nprint(f([1, 7, 8]))", "[1, 2, 0]\n7");
    prints("for a in 0..2 {\n for b in 0..9 {\n  let _x = \"{a}{if b == 1 { break } else { b }}\"\n  print(_x)\n }\n}", "00\n10");
}

#[test]
fn matching() {
    let shapes = "enum S { A\n B(Int)\n C(Int, S?) }\n";
    prints(&format!("{shapes}fn f(s: S) -> Str {{\n match s {{\n S.A => \"a\"\n S.B(0) => \"zero\"\n S.B(n) => \"b{{n}}\"\n S.C(n, some(S.B(m))) => \"c{{n}}b{{m}}\"\n S.C(_, _) => \"c\"\n }}\n}}\nfor s in [S.A, S.B(0), S.B(5), S.C(1, some(S.B(2))), S.C(1, none)] {{ print(f(s)) }}"), "a\nzero\nb5\nc1b2\nc");
    rejects(&format!("{shapes}fn f(s: S) {{ match s {{ S.A => print(1), S.B(_) => print(2) }} }}"), "does not cover `S.C(_, _)`");
    rejects(
        &format!("{shapes}fn f(s: S) {{ match s {{ S.A => print(1), S.B(1) => print(2), S.C(_, _) => print(3) }} }}"),
        "does not cover `S.B(_)`",
    );
    rejects(
        &format!("{shapes}fn f(s: S) {{ match s {{ S.A => print(1), S.B(_) => print(2), S.C(_, none) => print(3) }} }}"),
        "does not cover `S.C(_, some(_))`",
    );
    rejects("match true { true => print(1) }", "does not cover `false`");
    rejects("match 5 { 1 => print(1) }", "does not cover every value");
    rejects("let x: Int? = none\nmatch x { some(_) => print(1) }", "does not cover `none`");
    rejects(&format!("{shapes}match S.A {{ S.D => print(1), _ => print(2) }}"), "has no variant `D`");
    rejects(&format!("{shapes}match S.A {{ S.B => print(1), _ => print(2) }}"), "holds 1 value(s), but the pattern has 0");
    prints("match \"b\" { \"a\" => print(1), \"b\" => print(2), _ => print(3) }", "2");
    prints("match -1 { -1 => print(\"minus\"), _ => print(\"other\") }", "minus");
    prints("var t = 0\nmatch some(3) { some(n) => t += n, none => t = -1 }\nprint(t)", "3");
}

#[test]
fn optional_values() {
    prints("let a: Int? = none\nprint(a ?? 5)\nprint(some(1) ?? 5)\nprint(a ?? none ?? 7)", "5\n1\n7");
    prints("if let some(x) = [1, 2].last() { print(x) } else { print(\"empty\") }", "2");
    prints("var s = [1, 2]\nwhile let some(x) = s.pop() { print(x) }", "2\n1");
    prints("fn f(xs: List[Int]) -> Int? { some(xs.first()? + 1) }\nprint(f([1]))\nprint(f([]))", "some(2)\nnone");
    prints("let x: Int?? = some(none)\nprint(x)".replace("Int??", "Option[Int?]").as_str(), "some(none)");
    rejects("let x: Int = [1].first()", "this may be `none`");
    rejects("let x: Int? = 5", "wrap the value: `some(value)`");
    rejects("print([1].first() + 1)", "this may be `none`");
    rejects("print(null)", "there is no null");
    rejects("print(1 ?? 2)", "needs an optional value");
    panics("print([].first().expect(\"has items\") + 1)", "has items");
}

#[test]
fn results() {
    let f = "fn f(n: Int) -> Result[Int] { if n < 0 { fail(\"negative\") } else { ok(n) } }\n";
    prints(
        &format!("{f}fn g(n: Int) -> Result[Int] {{ ok(f(n)? * 2) }}\nprint(g(2))\nprint(g(-1))"),
        "ok(4)\nerr(Error { message: \"negative\" })",
    );
    rejects(&format!("{f}f(1)"), "the error is ignored");
    rejects(&format!("{f}fn g() {{ f(1) }}"), "the error is ignored");
    rejects(&format!("{f}for i in 0..2 {{ f(i) }}"), "the error is ignored");
    prints(&format!("{f}_ = f(-1)\nprint(1)"), "1");
    rejects(&format!("{f}fn g() {{ print(f(1)?) }}"), "return `Result[()]`");
    rejects(&format!("{f}fn g() -> Int? {{ some(f(1)?) }}"), "would return Result");
    rejects("fn g() -> Result[Int] { ok([1].first()?) }", "`value.or_fail(\"message\")?`");
    rejects(&format!("{f}print(f(1) ?? 0)"), "carries an error");
    let o = go(&format!("{f}print(1)\nprint(f(-1)?)\nprint(2)")).unwrap();
    assert_eq!((o.text.as_str(), o.status, o.err.as_str()), ("1\n", 1, "error: negative\n"));
    let o = go(&format!("{f}fn main() -> Result[()] {{\n print(f(-1)?)\n ok()\n}}")).unwrap();
    assert_eq!((o.status, o.err.as_str()), (1, "error: negative\n"));
    prints(
        "enum E { Bad(Int) }\nfn f() -> Result[Int, E] { err(E.Bad(3)) }\nmatch f() { ok(_) => print(0), err(E.Bad(n)) => print(n) }",
        "3",
    );
}

// ---- functions and types ----

#[test]
fn functions() {
    prints("fn fact(n: Int) -> Int { if n <= 1 { 1 } else { n * fact(n - 1) } }\nprint(fact(20))", "2432902008176640000");
    prints("print(even(10))\nfn even(n: Int) -> Bool { if n == 0 { true } else { odd(n - 1) } }\nfn odd(n: Int) -> Bool { if n == 0 { false } else { even(n - 1) } }", "true");
    prints("fn twice(f: fn(Int) -> Int, x: Int) -> Int { f(f(x)) }\nfn inc(x: Int) -> Int { x + 1 }\nprint(twice(inc, 5))\nprint(twice(fn(x) { x * x }, 3))", "7\n81");
    prints(
        "fn adder(n: Int) -> fn(Int) -> Int { fn(x) { x + n } }\nlet add2 = adder(2)\nprint(add2(5))\nprint([1, 2].map(adder(10)))",
        "7\n[11, 12]",
    );
    prints("fn deep(a: Int) -> fn() -> fn() -> Int { fn() { fn() { a * 2 } } }\nprint(deep(4)()())", "8");
    rejects("fn f(x) { }", "parameter `x` needs a type");
    rejects("fn f() -> Int { }", "must end with a value of type Int");
    rejects("fn f() -> Int { \"a\" }", "expected Int, found Str");
    rejects("fn f(a: Int) { print(a) }\nf()", "takes 1 argument(s), found 0");
    rejects("fn f() { }\nfn f() { }", "defined twice");
    rejects("fn print() { }", "built-in function");
    rejects("let x = 5\nx(1)", "Int is not a function");
    rejects("native fn f()", "reserved for the standard library");
    rejects("fn f() { return 1 }", "expected (), found Int");
    rejects("let secret = 1\nfn f() -> Int { secret }", "pass it as a parameter");
}

#[test]
fn deep_recursion_is_an_error_not_a_crash() {
    prints("fn down(n: Int) -> Int { if n == 0 { 0 } else { 1 + down(n - 1) } }\nprint(down(90000))", "90000");
    panics("fn f(n: Int) -> Int { f(n + 1) + 1 }\nprint(f(0))", "too many nested calls");
}

#[test]
fn deep_data_is_safe() {
    let list = "enum L { End\n Node(Int, L) }\nfn build(n: Int) -> L {\n var l = L.End\n for i in 0..n { l = L.Node(i, l) }\n l\n}\n";
    prints(&format!("{list}let a = build(300000)\nlet b = build(300000)\nprint(a == b)"), "true");
    prints(&format!("{list}print(\"{{build(100000)}}\".len() > 100000)"), "true");
    prints(
        "var f = fn(x: Int) { x }\nfor _ in 0..200000 {\n let g = f\n f = fn(x: Int) { if x < 0 { g(x) } else { x } }\n}\nprint(f(5))",
        "5",
    );
}

#[test]
fn structs_and_enums() {
    let p = "struct P {\n x: Int\n y: Int\n fn sum(self) -> Int { self.x + self.y }\n fn zero() -> P { P { x: 0, y: 0 } }\n}\n";
    prints(
        &format!("{p}let p = P {{ y: 2, x: 1 }}\nprint(p)\nprint(p.sum())\nprint(P.zero() == P {{ x: 0, y: 0 }})"),
        "P { x: 1, y: 2 }\n3\ntrue",
    );
    // Written order decides the order of evaluation.
    prints(
        &format!("{p}fn say(n: Int) -> Int {{\n print(n)\n n\n}}\nlet p = P {{ y: say(1), x: say(2) }}\nprint(p)"),
        "1\n2\nP { x: 2, y: 1 }",
    );
    rejects(&format!("{p}let p = P {{ x: 1 }}"), "missing: y");
    rejects(&format!("{p}let p = P {{ x: 1, y: 2, z: 3 }}"), "no field `z`");
    rejects(&format!("{p}let p = P {{ x: 1, x: 2, y: 3 }}"), "set twice");
    rejects(&format!("{p}print(P.zero().z)"), "has no field `z`");
    rejects(&format!("{p}print(P.sum())"), "needs a value");
    rejects(&format!("{p}print(P.zero().zero())"), "belongs to the type");
    rejects(&format!("{p}print(P.zero().sum)"), "call it with `()`");
    rejects("struct A { x: B }", "unknown type `B`");
    rejects("struct Int { }", "built-in type");
    prints("enum T { Leaf\n Node(T, Int, T)\n fn sum(self) -> Int {\n match self {\n T.Leaf => 0\n T.Node(l, n, r) => l.sum() + n + r.sum()\n }\n }\n}\nprint(T.Node(T.Node(T.Leaf, 1, T.Leaf), 2, T.Leaf).sum())", "3");
}

#[test]
fn variants_as_functions() {
    prints(
        "enum M { Name(Str)\n Pair(Int, Int)\n None2 }\nprint([\"a\", \"b\"].map(M.Name))\nlet f = M.Pair\nprint(f(1, 2))",
        "[M.Name(\"a\"), M.Name(\"b\")]\nM.Pair(1, 2)",
    );
    prints("enum Box[T] { Full(T)\n Empty }\nprint([1].map(Box.Full))", "[Box.Full(1)]");
    rejects("enum M { Name(Str) }\nlet m: M = M.Name", "expected M, found fn(Str) -> M");
    rejects("enum M { Name(Str) }\nprint([1].map(M.Name))", "found");
}

#[test]
fn generics_and_bounds() {
    prints("struct Pair[A, B] {\n a: A\n b: B\n fn flip(self) -> Pair[B, A] { Pair { a: self.b, b: self.a } }\n}\nprint(Pair { a: 1, b: \"x\" }.flip())", "Pair { a: \"x\", b: 1 }");
    prints(
        "fn pick[T](c: Bool, a: T, b: T) -> T { if c { a } else { b } }\nprint(pick(true, 1, 2))\nprint(pick(false, \"a\", \"b\"))",
        "1\nb",
    );
    rejects("fn f[T](a: T, b: T) -> Bool { a == b }", "add the bound: `[T: Eq]`");
    rejects("fn f[T](a: T, b: T) -> Bool { a < b }", "add the bound: `[T: Ord]`");
    rejects("fn f[T](a: T) -> T { a + a }", "does not work on T");
    prints("fn same[T: Eq](a: T, b: T) -> Bool { a == b }\nprint(same([1], [1]))", "true");
    rejects("fn same[T: Eq](a: T, b: T) -> Bool { a == b }\nlet f = fn(x: Int) { x }\nprint(same(f, f))", "functions cannot be compared");
    rejects("print([1.5: 1])", "cannot be used as a Map key");
    rejects("struct S { f: Float }\nlet m: Map[S, Int] = [:]", "Map key");
    rejects("var x = [[1], [0]]\nx.sort()", "only Int, Float and Str have an order");
    rejects("fn f[T: Big](a: T) { print(a) }", "unknown trait `Big`");
    rejects("let x = []", "cannot work out the type of `x`");
    rejects("let f = fn(x) { x }", "cannot work out the type of");
    prints("var x = []\nx.push(1)\nprint(x)", "[1]");
    // An infinite type must be refused, not looped over.
    rejects("var x = []\nx.push(x)", "expected");
}

#[test]
fn collections() {
    prints("var m = [\"a\": 1]\nm[\"b\"] = 2\nm[\"a\"] += 10\nprint(m)\nprint(m.get(\"z\"))\nprint(m.remove(\"a\"))\nprint(m.has(\"a\"))\nprint(m.len())", "[\"a\": 11, \"b\": 2]\nnone\nsome(11)\nfalse\n1");
    prints("var m: Map[Str, List[Int]] = [:]\nm[\"a\"] = []\nm[\"a\"].push(1)\nprint(m)", "[\"a\": [1]]");
    prints("let a = Set.from([3, 1, 3])\nlet b = Set.from([1, 2])\nprint(a.union(b))\nprint(a.intersect(b))\nprint(a.difference(b))\nprint(a.has(3))", "Set[1, 2, 3]\nSet[1]\nSet[3]\ntrue");
    prints("print([3, 1, 2].sorted())\nprint([1, 2, 3].reversed())\nprint([1, 2, 3, 4].slice(1, 3))\nprint([1, 2].concat([3]))\nprint([[1], [2]].contains([2]))", "[1, 2, 3]\n[3, 2, 1]\n[2, 3]\n[1, 2, 3]\ntrue");
    prints("var w = [\"bb\", \"a\", \"cc\", \"d\"]\nw.sort_by(fn(a, b) { a.len() < b.len() })\nprint(w)", "[\"a\", \"d\", \"bb\", \"cc\"]");
    prints(
        "print([1, 2, 3].fold(\"\", fn(s, n) { \"{s}{n}\" }))\nprint([1, 5, 2].max())\nprint([1.5, 0.5].min())",
        "123\nsome(5)\nsome(0.5)",
    );
    prints("var f = [2.0, 0.0 / 0.0, 1.0]\nf.sort()\nprint(f)", "[1.0, 2.0, NaN]");
    panics("print([1, 2][2])", "index 2 is out of range for a list of 2 item(s)");
    panics("print([1, 2][-1])", "index -1 is out of range");
    panics("var x = [1]\nx[1] = 2", "index 1 is out of range");
    panics("print([\"a\": 1][\"b\"])", "key \"b\" is not in the map");
    panics("var m = [\"a\": 1]\nm[\"b\"] += 1", "not in the map");
    panics("var x = [1]\n_ = x.remove(5)", "cannot remove item 5");
    panics("print(List.filled(-1, 0))", "must not be negative");
    panics("print(List.filled(9999999999, 0))", "too many");
}

#[test]
fn constants() {
    prints(
        "const a = 2\nconst b = a * 3\nconst names = [\"x\", \"{b}\"]\nfn f() -> Int { b }\nprint(f())\nprint(names)",
        "6\n[\"x\", \"6\"]",
    );
    rejects("const a = b\nconst b = 1", "before it is defined");
    rejects("const a = input(\"\")", "must be a fixed value");
    panics("const a = 1 / 0\nprint(1)", "division by zero");
}

#[test]
fn unused_and_unreachable() {
    rejects("1 + 2", "never used");
    rejects("let x = 1\nx == 2", "never used");
    rejects("let x = 1\nlet x = 2", "already exists here");
    prints("let x = 1\nif true {\n let x = 2\n print(x)\n}\nprint(x)", "2\n1");
}

// ---- syntax ----

#[test]
fn syntax_errors_are_helpful() {
    rejects("let x = 1;", "no `;` is needed");
    rejects("if a && b { }", "use `and`");
    rejects("let x = 'a'", "double quotes");
    rejects("print(\"abc", "never closed");
    rejects("print((1)", "never closed");
    rejects("let x = [1, 2)", "does not match");
    rejects("}", "no matching");
    rejects("print(\"{\")", "never closed");
    rejects("print(\"}\")", "write `\\}`");
    rejects("print(\"{}\")", "no value inside");
    rejects("let 5 = 1", "expected a variable name");
    rejects("let mut x = 1", "write `var name = ...`");
    rejects("if x = 1 { }", "use `==`");
    rejects("let x = 99999999999999999999", "too large");
    rejects("let x = 12abc", "followed directly by letters");
    rejects("let ünï = 1", "a-z, A-Z");
    rejects("def f() { }", "functions start with `fn`");
    rejects("let match = 1", "reserved word");
    rejects("struct point { }", "capital letter");
    rejects("let X = 1", "lowercase letter");
    rejects("let x = (1, 2)", "tuples are not supported");
    rejects("let x", "starting value");
}

#[test]
fn line_continuation() {
    prints("let x = 1 +\n 2\nprint(x)", "3");
    prints("let x = [\n 1,\n 2,\n]\nprint(x\n .map(fn(n) { n + 1 })\n // note\n .len())", "2");
    prints("print([1, 2]\n .len())", "2");
}

#[test]
fn hostile_nesting_is_refused() {
    for n in [1_000, 100_000] {
        for (a, b) in [("(", ")"), ("[", "]"), ("{", "}"), ("-", "1"), ("not ", "true"), ("if true {", "}"), ("fn() {", "}")] {
            let _ = go(&format!("let x = {}{}", a.repeat(n), b.repeat(n))).map(|_| panic!("accepted {a} x {n}"));
        }
        assert!(go(&format!("print({}1)", "1 + ".repeat(n + 1))).is_err());
        assert!(go(&format!("let x: {}Int{} = 1", "List[".repeat(n), "]".repeat(n))).is_err());
        assert!(go(&format!("if true {{ }}{}", " else if true { }".repeat(n))).is_err());
        assert!(go(&format!("let x = 1{}", ".abs()".repeat(n + 1))).is_err());
    }
    prints(&format!("print({}1)", "1 + ".repeat(900)), "901");
    prints(&format!("print({}1{})", "(".repeat(100), ")".repeat(100)), "1");
}

#[test]
fn growing_types_are_refused() {
    let p = "struct P[T] {\n a: T\n b: T\n}\nfn dup[T](x: T) -> P[P[T]] { panic(\"\") }\nstruct Q[A, B] {\n a: A\n b: B\n}\nfn two[T](x: T) -> Q[T, T] { Q { a: x, b: x } }\n";
    rejects(&format!("{p}let x = {}1{}", "two(".repeat(60), ")".repeat(60)), "too large");
    let lets: String = (0..60).map(|i| format!("let v{} = Q {{ a: v{i}, b: v{i} }}\n", i + 1)).collect();
    rejects(&format!("{p}let v0 = 1\n{lets}"), "too large");
}

// ---- library and safety ----

#[test]
fn files_need_permission() {
    let t = "import std.fs\nmatch fs.read_text(\"/etc/hostname\") { ok(_) => print(1), err(_) => print(2) }";
    panics(t, "--allow-read");
    panics("import std.fs\n_ = fs.write_text(\"/tmp/reed-should-not-exist\", \"x\")", "--allow-write");
    assert!(!std::path::Path::new("/tmp/reed-should-not-exist").exists());
    panics("import std.env\nprint(env.get(\"PATH\"))", "--allow-env");
    prints("import std.env\nprint(env.args())", "[\"one\", \"two\"]");
}

#[test]
fn exit_codes() {
    let o = go("import std.env\nprint(1)\nenv.exit(7)").unwrap();
    assert_eq!((o.text.as_str(), o.status), ("1\n", 7));
}

#[test]
fn modules_are_checked() {
    rejects("import std.nope", "available: std.bytes, std.crypto");
    rejects("import fs", "only `std` modules");
    rejects("print(math.pi)", "unknown name `math`");
    rejects("import std.math\nprint(math.pie)", "did you mean `pi`?");
    rejects("import std.json\nprint(json.write(json.of(1)))", "is private");
    rejects("import std.math\nimport std.math\nlet math = 1\nprint(math.pi)", "has no field");
    prints("import std.math\nprint(math.gcd(12, 18))\nprint([1, 2].map(fn(x) { x.to_float() * math.pi }).len())", "6\n2");
}

#[test]
fn traces_name_the_caller() {
    let o = go("fn inner(xs: List[Int]) -> Int { xs[3] }\nfn outer() -> Int { inner([1]) }\nprint(outer())").unwrap();
    assert!(o.err.contains("t.reed:1:34 in inner") && o.err.contains("t.reed:2:21 in outer") && o.err.contains("t.reed:3:7"), "{}", o.err);
}

#[test]
fn traits() {
    let shapes = "trait Shape {
    fn area(self) -> Float
    fn name(self) -> Str { \"shape\" }
    fn show(self) -> Str { \"{self.name()} {self.area()}\" }
}
struct Circle { r: Float }
impl Shape for Circle {
    fn area(self) -> Float { 3.0 * self.r * self.r }
    fn name(self) -> Str { \"circle\" }
}
impl Shape for Int { fn area(self) -> Float { self.to_float() } }
impl[T: Shape] Shape for List[T] { fn area(self) -> Float { self.fold(0.0, fn(t, s) { t + s.area() }) } }
fn show_all[T: Shape](xs: List[T]) { for x in xs { print(x.show()) } }
";
    prints(
        &format!("{shapes}show_all([Circle {{ r: 1.0 }}])\nshow_all([[1, 2], []])\nprint(5.name())"),
        "circle 3.0\nshape 3.0\nshape 0.0\nshape",
    );
    // `mut self`, more than one trait, and an extra type parameter on the function.
    prints(
        "trait Grow { fn grow(mut self, by: Int) }
trait Pair { fn with[U](self, other: U) -> List[U] }
impl Grow for Int { fn grow(mut self, by: Int) { self += by } }
impl Pair for Int { fn with[U](self, other: U) -> List[U] { [other].concat([other]) } }
fn go[T: Grow + Pair](x: T) -> T {
    var y = x
    y.grow(2)
    print(y.with(true))
    y
}
print(go(1))",
        "[true, true]\n3",
    );
    prints("trait Same { fn same(self, other: Self) -> Bool }\nimpl Same for Str { fn same(self, other: Str) -> Bool { self.lower() == other.lower() } }\nfn f[T: Same](a: T, b: T) -> Bool { a.same(b) }\nprint(f(\"A\", \"a\"))", "true");
    let no = |more: &str, want: &str| rejects(&format!("{shapes}{more}"), want);
    no("show_all([\"a\"])", "Str does not implement `Shape`");
    no("show_all([[\"a\"]])", "does not implement `Shape`");
    no("fn f[T](x: T) -> Float { x.area() }", "values of type T have no");
    no("impl Shape for Int { fn area(self) -> Float { 1.0 } }", "already implemented for Int");
    no("impl Shape for Str { fn name(self) -> Str { self } }", "missing `area`");
    no("impl Shape for Str { fn area(self) -> Int { 1 } }", "announces `fn area(self) -> Float`");
    no("impl Shape for Str { fn area(self) -> Float { 1.0 }\nfn other(self) { } }", "has no function `other`");
    no("impl Shape for List[Int] { fn area(self) -> Float { 1.0 } }", "must cover the whole type");
    no("impl Nope for Int { }", "unknown trait `Nope`");
    no("trait Bad { fn make() -> Int }", "must start with `self`");
    // Found by fuzzing: this crashed the compiler when the function was called.
    no(
        "trait Bad { fn make() -> Int }\nimpl Bad for Int { fn make() -> Int { 1 } }\nfn f[T: Bad](x: T) -> Int { x.make() }",
        "must start with `self`",
    );
    no("trait Eq { }", "already in use");
    no("trait Shape { }", "defined twice");
    no("trait Two { fn area(self) -> Int }\nimpl Two for Int { fn area(self) -> Int { 1 } }\nprint(1.area())", "several traits");
    no("fn f[T: Shape](x: T) { g(x) }\nfn g[T: Shape + Key](x: T) { }", "add the bound: `[T: Key]`");
}

#[test]
fn patterns_with_alternatives_and_conditions() {
    prints(
        "fn kind(n: Int) -> Str {
    match n {
        0 => \"zero\"
        1 | 2 => \"few\"
        x if x < 0 => \"below {x}\"
        x if x > 100 and x != 200 => \"many\"
        _ => \"some\"
    }
}
print([0, 2, -3, 101, 200].map(kind))
print(match some(3) { some(1 | 3) => \"a\", some(_) | none => \"b\" })
if let some(1 | 2) = some(2) { print(\"yes\") }",
        "[\"zero\", \"few\", \"below -3\", \"many\", \"some\"]\na\nyes",
    );
    rejects("match 1 { x if x > 0 => {} }", "does not cover");
    rejects("match true { true => {}, false if 1 > 2 => {} }", "does not cover `false`");
    prints("match true { true | false => print(1) }", "1");
    rejects("match some(1) { some(x) | none => {} }", "cannot give names");
    rejects("match 1 { _ if 1 => {} }", "expected Bool");
}

#[test]
fn several_mistakes_are_reported_at_once() {
    let e = go("let a = = 1\nfn f() {\n    let b 2\n    let c = \n}\nlet d: = 3\nprint(1)").err().unwrap();
    assert_eq!(e.matches("error:").count(), 4, "{e}");
    rejects("let a = (1\nlet b = ]", "opened on line 1");
}

#[test]
fn grouped_types() {
    prints(
        "fn f(g: (fn(Int) -> Int)?) -> Int { match g { some(h) => h(2), none => 0 } }\nprint([f(none), f(some(fn(x) { x * 3 }))])",
        "[0, 6]",
    );
    rejects("fn f(x: (Int, Int)) { }", "tuples are not supported");
}

#[test]
fn list_helpers() {
    prints(
        "let n = [3, 1, 3, 2]
print([n.take(2), n.skip(3), n.skip(9), n.unique(), n.flat_map(fn(x) { [x, x] }).take(3)])
print(n.chunks(3))
print(n.count(fn(x) { x == 3 }))
print(n.group_by(fn(x) { x % 2 == 0 }))",
        "[[3, 1], [2], [], [3, 1, 2], [3, 3, 1]]\n[[3, 1, 3], [2]]\n2\n[false: [3, 1, 3], true: [2]]",
    );
}

#[test]
fn habits_from_other_languages_get_help() {
    for (program, hint) in [
        ("let a: int = 1", "write `Int`"),
        ("let a: string = \"\"", "write `Str`"),
        ("var x = 1\nx++", "write `x += 1`"),
        ("let b = true\nlet a = b ? 1 : 2", "if condition { a } else { b }"),
        ("let f = x => x + 1", "fn(x) { ... }"),
        ("print \"hi\"", "write `print(...)`"),
        ("console.log(\"x\")", "use `print(...)`"),
        ("let n = \"a\".length", "use `.len()`"),
        ("let n = [1].includes(1)", "use `.contains(value)`"),
        ("let n = [\"a\": 1].contains(\"a\")", "use `.has(key)`"),
        ("let n = [\"a\"].join(\",\")", "join from the text between"),
        ("if 1 { print(1) }", "like `n != 0`"),
        ("let a = 3 / 2.0", "make both Float"),
        ("let a = [1]\ntest \"x\" { assert(a.len() == 1) }", "functions and tests cannot see"),
    ] {
        rejects(program, hint);
    }
}

#[test]
fn typed_json_needs_a_type_that_json_can_hold() {
    let to = |ty: &str| {
        format!("import std.json\nstruct F {{ f: fn(Int) -> Int }}\nstruct G[T] {{ next: G[List[T]]? }}\nlet v: Result[{ty}] = json.to(json.Json.Null)\nprint(v)")
    };
    prints(&to("Int?"), "ok(none)");
    prints(&to("()"), "ok(())");
    rejects(&to("F"), "fn(Int) -> Int cannot be read from JSON");
    rejects(&to("Map[Bool, Int]"), "only maps with Str or Int as keys");
    rejects(&to("G[Int]"), "too large");
    rejects(&to("Error"), "Error cannot be read from JSON");
    rejects("import std.json\nprint(json.to(json.Json.Null).is_ok())", "cannot work out which type to read");
    rejects("import std.json\nlet f = json.to", "can only be called directly");
    rejects(
        "import std.json\nfn load[T](j: json.Json) -> Result[T] { json.to(j) }\nlet a: Result[Int] = load(json.Json.Null)",
        "needs a real type here, not a type parameter",
    );
    // A module that makes its values itself keeps that right.
    rejects("import std.json\nimport std.web\nlet v: Result[web.Step[Int, Int]] = json.to(json.Json.Null)", "cannot be read from JSON");
}

/// Things that people write who know another language. Every one must say how it is written here.
#[test]
fn more_habits_from_other_languages_get_help() {
    let start = r#"struct Point { x: Int, y: Int }
enum Color { Red, Green }
fn pt() -> Point { Point { x: 1, y: 2 } }
fn two(a: Int, b: Int) -> Int { a + b }
let x: Int? = some(1)
let n = 3
let list = [3, 1, 2]
let map = ["a": 1]
let s = "text"
"#;
    for (line, help) in HABITS {
        let text = format!("{start}{line}\n");
        let Err(e) = go(&text) else { panic!("should not compile: {line}") };
        assert!(e.contains(&format!("= help: {help}")), "{line}\nexpected: {help}\nfound: {e}");
    }
}
#[rustfmt::skip]
const HABITS: &[(&str, &str)] = &[
    (r#"for i in 0..=5 { print(i) }"#, r#"the end of a range is not part of it: write "#),
    (r#"if n in list { print(n) }"#, r#"use `list.contains(value)`, `text.contains(p"#),
    (r#"for i, v in list.enumerate() { print(v) }"#, r#"write `for i, item in list { ... }`"#),
    (r#"print(list.sum())"#, r#"use `math.sum(list)` from `import std.math`"#),
    (r#"print(s.trim_end())"#, r#"use `.trim()`; it takes the space away on bo"#),
    (r#"print(s.trim_start())"#, r#"use `.trim()`; it takes the space away on bo"#),
    (r#"print(x.unwrap_or(2))"#, r#"use `value ?? fallback`"#),
    (r#"print(x.unwrap_or_else(fn() { 2 }))"#, r#"use `value ?? fallback`"#),
    (r#"print(x.and_then(fn(v) { some(v) }))"#, r#"use `match value { some(x) => ..., none => n"#),
    (r#"for k, v in map.items() { print(k) }"#, r#"write a loop: `for key, value in map { ... }"#),
    (r#"print(map.map(fn(k, v) { v }))"#, r#"write a loop: `for key, value in map { ... }"#),
    (r#"let y = 1
let x2 = 2
let p = Point { y, x2 }"#, r#"write `y: y`"#),
    (r#"let p = Point { ..pt(), x: 1 }"#, r#"copy it and change what differs: `var p = ol"#),
    (r#"let c = Red"#, r#"write `Color.Red`"#),
    (r#"fn f(a: Int = 1) -> Int { a }"#, r#"write a second function, or take a struct an"#),
    (r#"print(two(a: 1, b: 2))"#, r#"give the values in the order of the paramete"#),
    (r#"print(two(a = 1, b = 2))"#, r#"give the values in the order of the paramete"#),
    (r#"print(list.map(|v| v + 1))"#, r#"a function value is written `fn(x) { ... }`"#),
    (r#"print(f"{n}")"#, r#"text needs no `f`: "{value}" always puts the"#),
    (r#"try { print(1) } catch { }"#, r#"there is no `try`: a function that can fail "#),
    (r#"loop { break }"#, r#"write `while true { ... }`"#),
    (r#"async fn f() { }"#, r#"functions are not marked: use `task.all` or "#),
    (r#"type Id = Int"#, r#"a type cannot have a second name; use a `str"#),
    (r#"print(list.iter().len())"#, r#"a list has `.map`, `.filter` and `for` itsel"#),
    (r#"print(list.len)"#, r#"write `.len()`"#),
    (r#"print(len(list))"#, r#"write `value.len()`"#),
    (r#"print(n ** 2)"#, r#"use `.pow(n)`"#),
    (r#"print(n // 2)"#, r#"`//` starts a comment; `/` alone divides who"#),
    (r#"let mut a = 1"#, r#"write `var name = ...` for a variable that c"#),
    (r#"int a = 5"#, r#"write `let name = value`; the type is found "#),
    (r#"const A = 1"#, r#"only types and enum variants start with a ca"#),
    (r#"for (let i = 0; i < 5; i++) { }"#, r#"statements end at the end of the line; no `;"#),
    (r#"print(s.format(1))"#, r#"put the value into the text: "{name}: {value"#),
    (r#"print("%d" % n)"#, r#"turn a value into text with "{value}""#),
    (r#"print(list[0:2])"#, r#"use `.slice(from, to)`"#),
    (r#"print(list[0..2])"#, r#"use `.slice(from, to)`"#),
    (r#"let t = (1, 2)"#, r#"use a struct with named fields"#),
    (r#"print(typeof(n))"#, r#"types are known before the program runs; an "#),
    (r#"if n { print(1) }"#, r#"a number is not a condition; compare it, lik"#),
    (r#"print(int("5"))"#, r#"write `text.to_int()`, which gives `Int?`"#),
    (r#"print(float(5))"#, r#"write `value.to_float()`"#),
    (r#"print(range(5))"#, r#"write `for i in 0..5 { ... }`"#),
    (r#"for i in range(5) { }"#, r#"write `for i in 0..5 { ... }`"#),
    (r#"raise "x""#, r#"return `fail("what went wrong")` from a func"#),
    (r#"throw "x""#, r#"return `fail("what went wrong")` from a func"#),
    (r#"print(`text {n}`)"#, r#"text uses double quotes: "like {this}""#),
    (r#"let a: [Int] = []"#, r#"a list is written `List[Int]`"#),
    (r#"let a: Vec<Int> = []"#, r#"the type inside is written in square bracket"#),
    (r#"let a: List<Int> = []"#, r#"the type inside is written in square bracket"#),
    (r#"fn g() -> void { }"#, r#"leave `-> ...` out if a function gives nothi"#),
    (r#"print(list.filter(x => x > 1))"#, r#"a function value is written `fn(x) { ... }`"#),
    (r#"let o = {"a": 1}"#, r#"a map is written `["a": 1]`, a struct value "#),
    (r#"let o = { a: 1 }"#, r#"a map is written `["a": 1]`, a struct value "#),
    (r#"from std import json"#, r#"write `import std.json`, then `json.parse(.."#),
    (r#"using std.json"#, r#"write `import std.json`, then `json.parse(.."#),
    (r#"use std::json"#, r#"write `import std.json`, then `json.parse(.."#),
    (r#"print(s.length())"#, r#"use `.len()`"#),
    (r#"print(s + 1)"#, r#"build text with "{name}: {value}""#),
    (r#"n += "a""#, r#"declare it with `var n = ...`"#),
    (r#"print(self.x)"#, r#"`self` exists only in functions of a struct,"#),
    (r#"pass"#, r#"an empty block is written `{ }`"#),
    (r#"do { } while true"#, r#"write `while true { ... }` with `if done { b"#),
    (r#"switch n { }"#, r#"use `match`"#),
    (r#"print(x?.y)"#, r#"handle the value with `match`, `??` or `.or_"#),
    (r#"print(x!)"#, r#"use `not`"#),
    (r#"print(list.len() as Float)"#, r#"use `.to_float()`, `.to_int()`, or "{value}""#),
    (r#"defer print(1)"#, r#"there is no `defer`: files and connections c"#),
    (r#"yield 1"#, r#"build a list with `.push(value)` and return "#),
    (r#"del n"#, r#"values are freed by themselves; use `.remove"#),
    (r#"global n"#, r#"a function sees constants only; pass values "#),
    (r#"lambda v: v"#, r#"a function value is written `fn(x) { ... }`"#),
    (r#"print(n & 1)"#, r#"use `and` for logic, or `a.bit_and(b)` for b"#),
    (r#"print(n | 1)"#, r#"for bits use `a.bit_or(b)`; for logic use `o"#),
    (r#"print(n << 1)"#, r#"use `.shift_left(bits)`"#),
    (r#"print(map["b"] ?? 1)"#, r#"`map[key]` stops the program if the key is m"#),
    (r#"print(map.get("b", 1))"#, r#"it is declared as `get(key: K)`"#),
    (r#"print(list.sort())"#, r#"declare it with `var list = ...`"#),
    (r#"print(s.isdigit())"#, r#"use `text.to_int().is_some()`"#),
    (r#"print(s.charAt(0))"#, r#"use `.slice(i, i + 1)`, or `.chars()` for al"#),
    (r#"print(parseInt("5"))"#, r#"write `text.to_int()`, which gives `Int?`"#),
    (r#"print(sorted(list))"#, r#"write `list.sorted()`"#),
    (r#"print(sum(list))"#, r#"use `math.sum(list)` from `import std.math`"#),
    (r#"print(max(1, 2))"#, r#"write `a.min(b)`, or `list.min()`; the same "#),
    (r#"print(abs(n))"#, r#"write `value.abs()`"#),
    (r#"print(-5.abs())"#, r#"write `(-5).abs()` or `-(5.abs())`"#),
    (r#"print(x ?? n >= 2)"#, r#"add parentheses: `(value ?? fallback) >= 2` "#),
    (r#"print(n == map.get("a") ?? 0)"#, r#"add parentheses around the part that may be "#),
    (r#"print("a" in map)"#, r#"use `list.contains(value)`, `text.contains(p"#),
    (r#"print(Point(1, 2))"#, r#"create one with `Point { field: value }` or "#),
    (r#"print(new Point(1, 2))"#, r#"write `Point { x: 1, y: 2 }`"#),
    (r#"let p = pt()
p.x = 5"#, r#"declare it with `var p = ...`"#),
    (r#"var q = list
q.push(1, 2)"#, r#"it is declared as `push(item: T)`"#),
    (r#"print(s.to_int() + 1)"#, r#"this may be `none`; use `value ?? fallback`,"#),
    (r#"print(input("a") + 1)"#, r#"this may be `none`; use `value ?? fallback`,"#),
    (r#"print(s.padStart(3))"#, r#"use `.pad_left(width, " ")`"#),
    (r#"print(s.title())"#, r#"write `text.slice(0, 1).upper() + text.slice"#),
    (r#"print(s.capitalize())"#, r#"write `text.slice(0, 1).upper() + text.slice"#),
    (r#"print(list.shift())"#, r#"use `.remove(0)`"#),
    (r#"print(list.some(fn(v) { v > 1 }))"#, r#"to ask whether one of them fits, use `.any(f"#),
    (r#"print(list.every(fn(v) { v > 1 }))"#, r#"use `.all(fn(x) { ... })`"#),
    (r#"print(map.keys)"#, r#"write `.keys()`"#),
    (r#"print(map.length)"#, r#"use `.len()`"#),
    (r#"print(map.delete("a"))"#, r#"use `.remove(key)`"#),
    (r#"print(map.getOrDefault("a", 1))"#, r#"use `.get(key) ?? fallback`"#),
];

#[test]
fn a_minus_before_a_method_must_be_clear() {
    rejects("print(-5.abs())", "write `(-5).abs()` or `-(5.abs())`");
    rejects("print(-2.5.floor())", "it is not clear whether `-`");
    prints(
        "let n = 5\nprint((-5).abs())\nprint(-(5.abs()))\nprint(-n.abs())\nprint(3 - 5.abs())\nprint(-2.5)\nprint(3 -2)",
        "5\n-5\n-5\n-2\n-2.5\n1",
    );
}

#[test]
fn a_fallback_before_a_comparison_must_be_clear() {
    let start = "let a: Int? = none\nlet b: Bool? = none\n";
    for line in ["a ?? 1 >= 2", "a ?? 1 == 2", "b ?? true and false", "b ?? true or false", "a ?? 1 ?? 2 < 3"] {
        rejects(&format!("{start}print({line})"), "it is not clear what belongs to `??`");
    }
    let good = "print((a ?? 1) >= 2)\nprint(b ?? (1 >= 2))\nprint(a ?? 1 + 2)\nprint(b ?? not true)\nprint(a ?? a ?? 7)\nprint([a ?? 1, 2])\nif b ?? true { print(\"yes\") }";
    prints(&format!("{start}{good}"), "false\nfalse\n3\nfalse\n7\n[1, 2]\nyes");
}

#[test]
fn signs_that_hide_code_are_refused() {
    // CVE-2021-42574: the text looks different from what the program does.
    for sign in ['\u{202a}', '\u{202b}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2068}', '\u{2069}'] {
        rejects(&format!("// admin {sign} only\nprint(1)"), "turns the text around here");
        rejects(&format!("print(\"a{sign}\")"), "in a string, write");
    }
    prints("print(\"a\\u{202e}b\".len())\nprint(\"اردو \u{200f}!\")", "3\nاردو \u{200f}!");
}

#[test]
fn a_struct_cannot_hold_itself() {
    rejects("struct A { a: A }\nprint(1)", "make it optional, `A?`");
    rejects("struct A { b: B }\nstruct B { c: Box[A] }\nstruct Box[T] { a: A, t: T }\nprint(1)", "without end");
    prints("struct T { v: Int, l: T?, all: List[T] }\nprint(T { v: 1, l: none, all: [] }.v)", "1");
}

#[test]
fn endless_lists_of_names_are_refused_at_once() {
    let names = |n: usize, f: fn(usize) -> String| (0..n).map(f).collect::<Vec<_>>().join("\n");
    let start = std::time::Instant::now();
    rejects(&format!("fn main() {{\n{}\n}}", names(70_000, |i| format!("let a{i} = {i}"))), "more than 10,000 parts");
    rejects(&names(70_000, |i| format!("let a{i} = {i}")), "more than 10,000 parts");
    rejects(&format!("struct S {{\n{}\n}}\nprint(1)", names(70_000, |i| format!("a{i}: Int"))), "more than 10,000 parts");
    prints(&format!("{}\nprint(a2999)", names(3000, |i| format!("let a{i} = {i}"))), "2999");
    assert!(start.elapsed().as_secs() < 60);
}

#[test]
fn the_wrong_pair_of_words_in_a_match_gives_one_error() {
    let missing = "let a: Int? = some(1)\nmatch a {\n    ok(n) => print(n + 1)\n    err(e) => print(e.message)\n}";
    rejects(missing, "use `some(...)` and `none`");
    rejects(
        "let a = \"1\".to_int().or_fail(\"x\")\nmatch a {\n    some(n) => print(n)\n    none => print(0)\n}",
        "use `ok(...)` and `err(...)`",
    );
    assert!(!go(missing).err().unwrap().contains("not known yet"));
    rejects("enum L { N  C(L) }", "a `,` between them");
}
