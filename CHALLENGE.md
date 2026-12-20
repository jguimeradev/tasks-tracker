# Challenge: rebuild `tasks` in seven useful languages

This app is small (about 1,900 lines of Rust) but touches the parts every real program needs: argument parsing, a data model, JSON files, text parsing and terminal output. That makes it a good project for learning a new language.

Rebuild it in each language below. The Rust version and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) are the spec.

## The languages

| # | Language | Where it's used | What it teaches you | CLI parsing | JSON |
| --- | --- | --- | --- | --- | --- |
| 1 | [TypeScript](https://www.typescriptlang.org/docs/) | Web front ends, Node.js back ends | Types on top of JavaScript, union types for `Status` and `Priority`, checking untrusted data | [`util.parseArgs`](https://nodejs.org/api/util.html) (stdlib) | `JSON` (built in) |
| 2 | [Python](https://docs.python.org/3/) | Scripting, data, AI, back ends | Dataclasses, type hints, writing a lot with little code | [`argparse`](https://docs.python.org/3/library/argparse.html) (stdlib) | [`json`](https://docs.python.org/3/library/json.html) (stdlib) |
| 3 | [PHP](https://www.php.net/manual/en/) | Websites, WordPress, Laravel and Symfony back ends | Backed enums for `Status` and `Priority`, typed and readonly properties, Composer packages | [Symfony Console](https://symfony.com/doc/current/components/console.html) | [`json_encode` / `json_decode`](https://www.php.net/manual/en/book.json.php) (stdlib) |
| 4 | [Go](https://go.dev/doc/) | Cloud services, DevOps and CLI tools | Simple types, explicit error values, shipping a single binary | [`flag`](https://pkg.go.dev/flag) (stdlib) or [cobra](https://github.com/spf13/cobra) | [`encoding/json`](https://pkg.go.dev/encoding/json) (stdlib) |
| 5 | [C#](https://learn.microsoft.com/en-us/dotnet/csharp/) | Business back ends, desktop apps, Unity games | Classes and records, LINQ for filtering and sorting | [System.CommandLine](https://learn.microsoft.com/en-us/dotnet/standard/commandline/) | [`System.Text.Json`](https://learn.microsoft.com/en-us/dotnet/standard/serialization/system-text-json/overview) (stdlib) |
| 6 | [Kotlin](https://kotlinlang.org/docs/home.html) | Android apps, JVM back ends | Null safety, data classes, sealed types, the JVM ecosystem | [Clikt](https://ajalt.github.io/clikt/) | [kotlinx.serialization](https://github.com/Kotlin/kotlinx.serialization) |
| 7 | [C](https://en.cppreference.com/w/c) | Operating systems, embedded devices, language runtimes | Pointers, manual memory management, building your own strings and lists | [`getopt_long`](https://man7.org/linux/man-pages/man3/getopt.3.html) (glibc) | [cJSON](https://github.com/DaveGamble/cJSON) |

All seven are widely used at work, and each covers a different area. TypeScript comes first because it builds on JavaScript; Python, PHP and Go are quick to pick up; C# and Kotlin bring bigger toolchains and a more object-oriented style. C comes last: the language is small, but you manage memory and build strings and lists yourself.

TypeScript tip: recent Node.js versions run `.ts` files directly, but only strip the types. Run `tsc --noEmit` to check them, and use union types instead of `enum`, which [that mode doesn't support](https://nodejs.org/api/typescript.html).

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
