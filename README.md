# Uredo

Uredo is an indentation-based language that compiles to readable Rust. A function
declaration tells you which arguments it borrows, mutates or takes by value.
The generated crate uses ordinary Rust dependencies and builds with Cargo.

[Try the browser playground](https://uredo.dubuisson.ch/) · [Read the manual](docs/MANUAL.md) · [Download the PDF](docs/MANUAL.pdf)

```uredo
##! A tiny address book.

@derive(Debug)
struct Contact:
    name: String
    email: String?

impl Contact:
    fn new(name: take String, email: take String?) -> Contact:
        Contact { name, email }

    fn domain(self) -> str?:
        email.as_deref()?.split('@').nth(1)

fn main():
    book = Vec::from([
        Contact::new(String::from("ada"), Some(String::from("ada@example.org"))),
        Contact::new(String::from("bob"), None),
    ])
    for c in book:
        print("{}: {}", c.name, c.domain().unwrap_or("-"))
```

`uredo run` prints `ada: example.org` / `bob: -`. Expand the generated Rust to see how the method borrows the contact and the loop borrows the collection.

<details>
<summary>Generated Rust</summary>


```rust
//! A tiny address book.

#[derive(Debug)]
struct Contact {
    name: String,
    email: ::core::option::Option<String>,
}

impl Contact {
    fn new(name: String, email: ::core::option::Option<String>) -> Contact {
        Contact { name, email }
    }

    fn domain(&self) -> ::core::option::Option<&str> {
        self.email.as_deref()?.split('@').nth(1)
    }
}

fn main() {
    let book = Vec::from([
        Contact::new(String::from("ada"), Some(String::from("ada@example.org"))),
        Contact::new(String::from("bob"), None),
    ]);
    for c in &book {
        ::std::println!("{}: {}", c.name, c.domain().unwrap_or("-"));
    }
}
```

</details>

The example illustrates six language rules.

- **Indentation replaces braces**, `#` replaces `//`, `@` replaces `#[…]`, `T?` replaces
  `Option<T>`, and `=` binds a new name where Rust writes `let`.
- **A parameter is a shared borrow unless its declaration says otherwise.** `name: take String`
  transfers ownership and is the only *annotation* that does; `self` is `&self`, `self: inout` is
  `&mut self`, `self: take` is `self`.
- **`str` and `[T]` mean `&str` and `&[T]`** in a parameter or return type, including under `?`.
- **Inside a method, a bare field name reads `self.field`** — `email` above — under conditions
  narrow enough to stay decidable from the source alone (§12.2).
- **Every decision is made from the declaration**, never from a type Uredo would have to infer or
  look up in a dependency. That is why the generated signature of a `pub` item cannot change when a
  dependency does, and why the whole lowering is one pass with no semantic engine behind it.
- **`rust { … }` is the escape hatch**, and it is expected to be used. Uredo is a surface, not a
  wall.

## Install and run

Install from the tagged source with Rust 1.85 or later. The compiler uses rustfmt
from the active toolchain.

```bash
rustup component add rustfmt
cargo install --git https://github.com/jimbotonic/Uredo.git --tag v0.0.2 --locked uredo
uredo new hello
cd hello
uredo run
uredo rust src/main.ure
uredo explain src/main.ure:5
```

To build a checkout locally, run the following from its root.

```bash
cargo build --release --manifest-path compiler/Cargo.toml
export PATH="$PWD/compiler/target/release:$PATH"
```

## Use Uredo in a Cargo workspace

In **v0.0.2**, a package's `build.rs` can call `uredo emit`. It indexes the
package's declarations once and writes Rust and source maps under
`OUT_DIR/uredo`. This lets a call in one module use the borrow declared in
another. Cargo rebuilds callers when that declaration changes.

Once the build script and target root are in place, use the normal workspace
commands. To see a compiler error at the original Uredo line, run
`uredo cargo check --workspace`. The same diagnostic mapping is available
for `build`, `test` and `clippy`. [Build script and target-root example](docs/MANUAL.md#15-the-toolchain)

For a standalone Uredo package, `uredo check`, `run`, `test` and `doc` lower
the package and delegate to Cargo. `uredo package` exports a Rust crate that
consumers can build with Cargo alone.

## What is in this repository

| Path | What it is |
|---|---|
| `DECISIONS.md` | **Why it is the way it is.** Short answers to what people ask for first — `take`, `var`, the turbofish, the apostrophes, why there is no type engine — each pointing at the section that owns the argument. Read it before proposing a change. |
| `docs/MANUAL.md` | **The manual — start here.** Teaches the language: install, the passing modes, optionals and errors, traits, interop, the toolchain, and the mistakes its author actually made. Every example in it is compiled by rustc in the test suite. |
| `docs/MANUAL.pdf` | The same manual, typeset: title page, table of contents, running heads and highlighted listings. `docs/pdf/build.sh` regenerates it from the markdown, so the two cannot drift. |
| `docs/UREDO_LANGUAGE_SPEC_v0.4.md` | The specification. §0 records every decision and its evidence; §1–§33 are the rules; §34 onward hold the acceptance criteria, the questions still open, and the record of how each claim was measured. It is a record, not an introduction — read the manual first. |
| `compiler/` | The reference compiler and CLI, in Rust. `cargo test` runs 200 tests. |
| `corpus/` | Twenty paired programs — Uredo and idiomatic Rust — that must print the same thing. `run.py` measures them; `perf.py` measures allocation, memory and binary size; `TOKENS.md` answers *how much does it save, and on what does that depend* across every pair this repository can measure, rather than with one number. |
| `docs/portfolio/` | 25 topics, one per language area, generated byte for byte by the compiler and checked by a golden test. |
| `editors/vscode/` | A VS Code extension that runs `uredo lsp`: diagnostics, hover, outline, go to definition, completion, formatting, and highlighting that hands `rust { … }` blocks to the Rust grammar. Its README says how to package and install it, and what silently stops it working. |
| `examples/compat/` | The ecosystem fixtures: serde, tokio, axum, sqlx, clap, wasm-bindgen, C FFI, proc macros, `build.rs`, `no_std` and the rest, one Cargo package each. |

## Status

**The v0.1 surface is frozen** (2026-09-12): no rule may change what existing source means without a
decision row and a migration. Every language rule in the spec is implemented and exercised. What is
built and what is not is recorded in one place — §0.1 of the spec — and that table governs wherever
another section sounds more finished than it is.

Every command the spec names is built. What is *not* finished is stated rather than implied.

- The language server's parser is **tolerant but not lossless**. Tolerant is why diagnostics,
  hover, the outline, jump-to-definition and completion all keep working on a file mid-edit: the
  parser recovers at item boundaries, so every item but the broken one is still there. Lossless is
  what it does not have — no trivia is kept, so the source cannot be reconstructed, which is what
  **rename and code actions** would need, and neither is offered.
- `uredo fix` has **no migrations to run**, the surface being frozen; what it does today is apply the
  findings whose rewrite provably changes no generated Rust.
- The compiler release is distributed as tagged source on GitHub. The install command above uses that tag.
- The `no_std` fixture builds for a bare-metal target and links its own allocator, but **no hardware
  or emulator executes it**, and that allocator frees nothing.
- The WebAssembly compatibility fixture runs in Node. The browser playground runs the Uredo compiler locally and sends generated Rust to the Rust Playground when you select **Run**.
- The §36 **runtime budget is retired rather than met**: its own control showed a cross-crate paired
  benchmark cannot resolve 2%, and instruction identity stands in its place.

**How many tokens it saves, and on what that depends.** A single figure invites the question
*which code?* and cannot answer it, so the answer is a distribution and a rule
([`corpus/TOKENS.md`](corpus/TOKENS.md), reproduced by `corpus/tokens.py`):

- **−3.8% to −18.5%, median −13.0%**, over 29 measured pairs — the twenty corpus programs, six
  pieces of real Rust round-tripped from other repositories, and three cuts of the REST service.
  The gated corpus figure, −13.4% on the application-style programs, is not wrong and is not
  typical: it sits near the top, because those programs were written to exercise language features
  and are dense in exactly what Uredo removes. (The v0.1 draft's 28.7% was a punctuation-dense best
  case and was never the target.)
- **Three quarters of everything removed is braces and semicolons.** The rest nearly cancels:
  `let`, call-site `&`, closure pipes and attribute brackets come off; the colon ending every block
  header and carrying every type annotation goes back on, and is the largest single cost. So the
  saving is proportional to how many **statements and blocks** the code has per token, and to
  nothing else — brace density is the only predictor with signal (r = +0.52); `::`, `<>`, `&` and
  identifier shares all correlate at |r| < 0.25.
- **Which means code dense in paths, generics or long call chains lands at the bottom** — the REST
  service's HTTP edge is −6.6% and its axum edge −5.6%, both spending over 5.8% of their tokens on
  `::` alone — **and code inside `rust { }` saves exactly nothing**, by construction. That last
  clause is the escape hatch working, not a caveat: a figure that hid it would be measuring the
  wrong thing.

Measured on the twenty-program corpus and its idiomatic Rust twins:

- **52 signature annotations against Rust's 109**, counting `take`, `inout`, `&`, `var` and lifetime
  ticks in parameter lists and return types.
- **64 of 64 non-generic parameters** get the same passing mode the idiomatic Rust chose.
- **Identical allocation counts and bytes** on all twenty, and identical peak live bytes on
  nineteen. The twentieth holds 15 bytes more, because Uredo's `for` iterates a place by shared
  reference where the Rust twin's loop consumes it.
- **No runtime regression measured** on the round-trip pieces (ratios 0.976–1.024), against a 2%
  budget whose floor is set by the benchmark method rather than by the machine.
- **191 of 191 functions opcode-identical** to their originals in the round-trip study, with equal
  instruction totals and alloca bytes, and 200,000 random inputs per piece agreeing.

## What Uredo is not

It does not replace Cargo, crates.io, rustc or LLVM; it adds no garbage collector and no runtime
ownership fallback; it invents no async runtime; it hides neither ownership, lifetimes, `unsafe`,
traits nor the error model; it adds no class hierarchy and none of Python's dynamic semantics; and
it wraps no crate in an Uredo-specific API.

The escape hatch is Rust itself.

## How this was built

Every rule that was a judgement call was decided the same way: measure it on real Rust first,
prototype it behind a switch, verify the claim in a shell rather than in prose, put it to a panel of
models with differentiated briefs, verify what the panel claims, then apply it with a test and a
decision row, keeping the losing arguments alongside the winning one. The reviews repeatedly
overturned the document, and the fixtures repeatedly overturned the reviews: most of the defects
found in the last week came from *building* something rather than from reading anything.

Where a decision could be wrong, the spec records what would reverse it and how that would be
counted — §38 — rather than only why it was taken.

## Licence

Dual-licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

**Why both**, which is the Rust ecosystem's convention and not an accident. Apache-2.0 carries an
express patent grant that MIT is silent about, so a user who needs that protection can take it; but
Apache-2.0's patent-retaliation terms count as further restrictions under GPLv2, so code under it
cannot be linked into a GPLv2-only project, and MIT can. Offering both lets each user take whichever
fits, and matches what Rust itself and most of the crates Uredo generates code against already use —
which means every licence scanner, corporate policy and contributor agreement in the ecosystem
already knows what to do with it. Apache-2.0 also declines to grant trademark rights explicitly
(§6 of that licence), which suits a project whose name is its own (§42).

Unless you state otherwise, any contribution you intentionally submit for inclusion shall be dual
licensed as above, without additional terms or conditions.
