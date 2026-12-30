{
  const app = @@APP@@;
  (globalThis.reedParts ||= {})["@@NAME@@"] = (place, bytes) => {
    const failed = (t) => { place.dataset.state = "failed"; console.error(t); };
    new Reed({
      ...app, routes: false, wasm: bytes, place, carry: true,
      onOutput: (t) => console.log(t.trimEnd()),
      onProblem: (t, mild) => mild ? console.warn(t) : failed(t),
      onDone: (isApp) => { if (isApp) place.dataset.state = "ready"; else if (place.dataset.state === "loading") failed("the program shows nothing"); },
    });
  };
}
