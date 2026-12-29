# NAME

A tool for the terminal.

```text
reed run count README.md      run it
reed test                     run the tests
reed build --exe              make one program that works without SoftReed
```

`src/main.reed` reads the arguments, `src/count.reed` does the work. What the tool may do is the line `allow` in `reed.toml`; a program made with `--exe` keeps it.
