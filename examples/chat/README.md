# Chat

A chat with an AI service. The answer appears while the service writes it.

1. Get a key from a service that speaks the chat API of OpenAI, for example Groq, which has a free plan.
2. Write it into a file `.env` in this folder: `AI_KEY=...`. Never share this file.
3. Build the page and start the server:

```text
reed build web/app.reed --allow-net=self --out=public/index.html
reed run
```

Then open http://127.0.0.1:8080. For another service add `AI_URL=...` and `AI_MODEL=...` to `.env`, and its host to `allow` in `reed.toml`.

**How it works.** The page sends the talk to `src/main.reed`, never to the AI service, so the key stays on the server. The server opens the answer (`http.request(...).open()`), takes the text out of each event, and passes it on (`server.stream`); the page adds each piece to the last message (`web.stream`).
