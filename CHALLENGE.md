# Challenge: rebuild `tasks` in five other languages

This app is small (about 1,900 lines of Rust) but touches the parts every real program needs: argument parsing, a data model, JSON files, text parsing and terminal output. That makes it a good project for learning a new language as a hobby.

Rebuild it in each language below. The Rust version and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) are the spec.

## The languages

| # | Language | What it teaches you | CLI parsing | JSON |
| --- | --- | --- | --- | --- |
| 1 | [Go](https://go.dev/doc/) | Simple types, explicit error values, a strong standard library | [`flag`](https://pkg.go.dev/flag) (stdlib) or [cobra](https://github.com/spf13/cobra) | [`encoding/json`](https://pkg.go.dev/encoding/json) (stdlib) |
| 2 | [Elixir](https://elixir-lang.org/docs.html) | Functional programming, immutable data, pattern matching, pipelines | [`OptionParser`](https://hexdocs.pm/elixir/OptionParser.html) (stdlib) | [Jason](https://hexdocs.pm/jason/) |
| 3 | [OCaml](https://ocaml.org/docs) | Strong type inference, variants for `Status` and `Priority`, modules | [Cmdliner](https://erratique.ch/software/cmdliner/doc/) | [Yojson](https://github.com/ocaml-community/yojson) |
| 4 | [Zig](https://ziglang.org/documentation/master/) | Manual memory management with allocators, no hidden control flow | [`std.process` args](https://ziglang.org/documentation/master/std/) or [zig-clap](https://github.com/Hejsil/zig-clap) | [`std.json`](https://ziglang.org/documentation/master/std/) (stdlib) |
| 5 | [Haskell](https://www.haskell.org/documentation/) | Pure functions, keeping IO at the edges, type classes | [optparse-applicative](https://hackage.haskell.org/package/optparse-applicative) | [aeson](https://hackage.haskell.org/package/aeson) |

The order goes roughly from the most familiar style to the least. Go is the gentlest start; Haskell will change how you think about the `store` and `main` split.

## Milestones

Do these in order for each language. Each one gives you a working program.

- [ ] **1. Model.** `Project` and `Task` types, `Status` and `Priority` enums, date parsing.
- [ ] **2. Storage.** Load and save `db.json` in the same format as the Rust version, with the temp-file-then-rename save. Bonus: both versions can read each other's file.
- [ ] **3. Core commands.** `project add/ls`, `add`, `ls`, `show`, `edit`, `start`, `done`, `rm`.
- [ ] **4. Listing.** Filters (`-p`, `-s`, `-P`, `--all`), sort order (priority, due date, id) and `-c` columns.
- [ ] **5. Styling.** Colours, tables and plain-text output when piped or when `NO_COLOR` is set.
- [ ] **6. Markdown.** `export`, then `import` with `--dry-run` and `--update`. Use `example.md` as a test file.
- [ ] **7. Tests.** Port the four parser tests from `src/markdown.rs`, then add your own for storage.

## Rules of the challenge

- Use the language's standard library first; add a package only for CLI parsing, JSON or colours.
- Keep the same command names and flags, so the README works for every version.
- Write down what surprised you in each language. Comparing notes at the end is half the fun.
