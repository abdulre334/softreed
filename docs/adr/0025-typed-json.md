# 25. JSON becomes your own type, and says no to what does not fit
**Status:** accepted

**Decision.** `json.to(j)` returns `Result[T]`. The type comes from the place where it is called. The compiler writes down what `T` looks like; a small reader in Rust compares it with the value.

**Why.** Every app that was built with SoftReed had twenty lines like `name: j.at("name").text() ?? ""`. They are boring, slow (twice the time), and they hide mistakes, because `??` turns damaged data into empty data.

**Rules**
- A missing field is an error, or `none` for an optional one. Go fills it with zero, which its users name as a source of mistakes: nobody can tell "0" from "not there".
- Names that the type does not have are ignored, so a server may add fields.
- `Int` does not take `1.5`. `Float` takes `1`, because JSON does not tell them apart.
- Enums look as `json.of` writes them, so a value survives the way there and back.
- A type with private fields of another module is refused at compile time. Otherwise JSON could make values that this module never allows.
- Functions, bytes, channels and type parameters are refused at compile time.

**Rejected.** Annotations on fields (`@json("user_name")`): new syntax for one library. A trait that every type implements by hand: the same twenty lines in another place.

**Cost.** `json.to` is known to the compiler, the only library function that is. It cannot be passed around as a value.
