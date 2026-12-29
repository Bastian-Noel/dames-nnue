# The engine

A modified copy of `shashki`, from [grok-rs/draughts](https://github.com/grok-rs/draughts) (MIT), version `65e90f5`. We added the rules of Brazil, Spain, England and Italy, with their tests.

| Build option | Rules |
|---|---|
| none | Russia |
| `--features brazil` | Brazil |
| `--features spain` | Spain |
| `--features england` | England |
| `--features italy` | Italy |

Only one option at a time.

**Speed.** Build from the root of the repository: `.cargo/config.toml` turns on the fast instructions of your processor there. Without them the engine prints "no vector instructions" and becomes slow with a network. A program built this way may not run on an older processor.

**Tests.** `cargo test --manifest-path shashki/Cargo.toml`, with the option of the country. Tests written for Russian rules are skipped for the countries where they do not apply.
