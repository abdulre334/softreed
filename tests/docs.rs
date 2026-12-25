//! Code in the documentation must be true: ```reed blocks run, ```reed reject blocks do not compile.
use softreed::diag::Sources;
use softreed::driver::{compile, execute, Root, Unit};
use softreed::natives::{Host, Perms, Program};
use softreed::vm::Vm;
use softreed::web::{start, Start};

#[test]
fn documentation_examples_work() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let work = move || {
        let mut n = 0;
        let mut files = vec![root.join("README.md")];
        files.extend(std::fs::read_dir(root.join("docs")).unwrap().map(|f| f.unwrap().path()).filter(|p| p.is_file()));
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap().replace("\r\n", "\n");
            for part in text.split("\n```reed").skip(1) {
                let (kind, rest) = part.split_once('\n').unwrap();
                let code = rest.split("\n```").next().unwrap();
                if kind.trim() == "web" {
                    let s =
                        Start { name: "doc.reed", text: code, modules: &[], stdin: "", storage: vec![], clock_ms: 0.0, seed: 1, path: "/" };
                    let (session, reply) = start(s);
                    assert!(session.is_some() && !reply.contains("\"problem\""), "{}: {reply}", f.display());
                    n += 1;
                    continue;
                }
                let mut src = Sources::default();
                let unit = Unit { name: "doc", module: "doc", text: code, root: Root::None, mode: Default::default() };
                let r = compile(&mut src, &unit).map_err(|d| d.iter().map(|d| src.render(d)).collect::<String>());
                match (kind.trim(), r) {
                    // Runs its `test` blocks; `main` may start a server.
                    ("test", Ok((c, _))) => {
                        assert!(!c.tests.is_empty(), "{}: no tests in\n{code}", f.display());
                        let program = Program::new(src, c);
                        let c = &program.code;
                        for (name, func) in &c.tests {
                            let mut host = Host::new(Perms::default(), vec![], false);
                            host.program = Some(program.clone());
                            let mut vm = Vm::new(c, &mut host);
                            let r = vm.init().and_then(|()| vm.call(*func));
                            assert!(r.as_ref().is_ok_and(|v| v.tag() == 0), "{}: {name}: {r:?}", f.display());
                        }
                    }
                    ("reject", r) => assert!(r.is_err(), "{}: should be rejected:\n{code}", f.display()),
                    ("", Ok((c, _))) => {
                        let (status, err) = execute(&Program::new(src, c), &mut Host::new(Perms::default(), vec![], false));
                        assert_eq!(status, 0, "{}: {err}\n{code}", f.display());
                    }
                    ("" | "test", Err(e)) => panic!("{}: {e}", f.display()),
                    (k, _) => panic!("{}: unknown kind of example `{k}`", f.display()),
                }
                n += 1;
            }
        }
        assert!(n > 15, "only {n} examples found");
    };
    std::thread::Builder::new().stack_size(256 << 20).spawn(work).unwrap().join().unwrap();
}
