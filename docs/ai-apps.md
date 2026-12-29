# Apps that use an AI service

SoftReed has no AI inside. It talks to services that speak the chat API of OpenAI, such as Groq, over HTTPS. Start with `reed new chat --ai`: a chat with a page, a server and tests.

## The one rule: the key stays on the server

A key in a page can be read by everybody who opens it. So an app has two halves:

| Half | Does | Knows the key |
|---|---|---|
| the page, `web/app.reed` | shows the talk, sends the question to *your* server | no |
| the server, `src/main.reed` | checks the question, adds your rules, asks the service | yes, from the file `.env` |

`.env` never belongs into Git; the projects of `reed new` leave it out.

## Ask once

```reed test
import std.env
import std.http
import std.json

struct Message {
    role: Str
    content: Str
}

struct Question {
    model: Str
    messages: List[Message]
}

fn body(text: Str) -> Str {
    let rules = Message { role: "system", content: "Answer in one sentence." }
    json.of(Question { model: "openai/gpt-oss-120b", messages: [rules, Message { role: "user", content: text }] }).encode()
}

/// The text at `choices[0].message.content`, if the answer has one.
fn text_of(answer: json.Json) -> Str? {
    answer.at("choices").item(0).at("message").at("content").text()
}

fn ask(key: Str, question: Str) -> Result[Str] {
    var r = http.request("POST", "https://api.groq.com/openai/v1/chat/completions")
    r.headers = ["authorization": "Bearer {key}", "content-type": "application/json"]
    r.body = body(question)
    let answer = r.send()?
    if not answer.is_ok() { return fail("the service answered with {answer.status}") }
    text_of(answer.json()?).or_fail("the answer has no text")
}

fn main() -> Result[()] {
    let key = env.load(".env")?.get("AI_KEY").or_fail("write AI_KEY=... into .env")?
    print(ask(key, "What is a reed?")?)
    ok()
}

test "the answer is found, and a strange one is not a crash" {
    let good = r#"{"choices": [{"message": {"content": "A plant."}}]}"#
    assert_eq(text_of(json.parse(good)?), some("A plant."))
    assert_eq(text_of(json.parse("[]")?), none)
}
```

```text
reed run --allow-read=.env --allow-net=api.groq.com ask.reed
```

## Show the answer while it comes

The server opens the answer and passes each piece on: [`server.stream`](backend.md#answers-that-come-piece-by-piece). The page adds each piece to the text: [`web.stream`](web-apps.md#answers-piece-by-piece-files). `examples/chat` is the whole thing, with a Stop button.

## Before others use it

- **Limit the length** of a question and the number of messages you pass on; every word costs money or quota. `examples/chat/src/talk.reed` shows how.
- **Limit how often** one visitor may ask. The [limits of the server](backend.md#limits) protect the server, not your bill.
- **Do not trust the answer.** Text of a model is text from outside: show it as text (`std.web` always does), never run it, never put it into SQL.
- **Say what you send away.** What people type goes to the service.
- **Expect failure.** `401`: wrong key. `429`: your quota is used up. No answer: the network. The example has a sentence for each.

## Tested

The code on this page runs in our tests with a made-up answer. The example was used with a pretended service on our computer, and an older version with Groq on a real Windows computer. Other services should work if they speak the same API; we have not tried them.
