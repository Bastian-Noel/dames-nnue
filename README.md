# Draughts NNUE

*[Version française](README.fr.md)*

Five small neural networks that play draughts (checkers) on 64 squares, one per country, and the engine that runs them. Each network weighs **36 KB** and also plays in a browser.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/elo-dark.svg">
  <img src="images/elo-light.svg" alt="Elo of our networks against public engines. Russia: +221 against KestoG, +168 against Kallisto. Brazil: +140 against Kallisto, −6 against Soberana. Italy: −1 against KingsRow. England: −64 against Checkers System Tal.">
</picture>

## The choices that matter

| Choice | Value | Why |
|---|---|---|
| Network size | **128** wide, 18,054 numbers | 256 gave no certain gain and runs slower |
| File size | **36,224 bytes** | loads at once, even on a phone |
| One network per country | 5 files | the rules change what a position is worth |
| Learning time | **43 min to 1 h 37** of RTX 5070 per country | several steps of 12 or 18 min, with 4 students each time |
| Total time | **1 h 05 to 2 h 50** per country, on a rented server | games, learning and matches included |
| Positions learned | 20 to 100 million at a time | from games between programs, no human games |
| Thinking time in tests | 20 ms per move | about 19 plies deep |
| To replace a champion | a gain larger than the margin, over 2,000 games | so that luck alone is rarely kept |

## The networks

| Country | File | Against the engine without a network | Against a public engine |
|---|---|---|---|
| Russia | [`russia.bin`](models/russia.bin) | +213 ± 15 | ahead of KestoG 1.4 and Kallisto 4 |
| Brazil | [`brazil.bin`](models/brazil.bin) | +201 ± 15 | almost level with Soberana, ahead of Kallisto 4 |
| Spain | [`spain.bin`](models/spain.bin) | +262 ± 16 | not tested yet |
| England | [`england.bin`](models/england.bin) | +164 ± 14, then +73 ± 7 over that version | behind Checkers System Tal, to be measured again |
| Italy | [`italy.bin`](models/italy.bin) | +246 ± 17 | level with KingsRow |

Elo compares programs with each other here. It is not a human rating. Details and limits: [Results](docs/RESULTS.md).

## Try it

You need [Rust](https://rustup.rs) 1.100 or later. For Italy:

```
cargo build --release --features italy --manifest-path shashki/Cargo.toml
./shashki/target/release/shashki
```

Then, in the program:

```
setoption name EvalFile value models/italy.bin
position startpos moves c3-d4
go movetime 1000
```

Other countries: `--features brazil`, `spain` or `england`. With no feature, the rules are Russian. **The network and the feature must be of the same country.** For a web page, see [In the browser](docs/BROWSER.md).

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/network-dark.svg">
  <img src="images/network-light.svg" alt="The board gives 128 inputs, then two times 128 sums, a clipped square, and one score.">
</picture>

The engine tries moves and the replies to them. At the end of each line, the network says who stands better. It learns in rounds:

```mermaid
flowchart LR
  A[The champion<br>plays itself] --> B[4 students<br>learn]
  B --> C[The best one meets<br>the champion, 2,000 games]
  C -->|certain gain| D[It becomes<br>champion]
  D --> A
  C -->|no certain gain| E[Done]
```

## What is here

| Folder | Content |
|---|---|
| [`models/`](models) | the five networks |
| [`shashki/`](shashki) | the engine, with the rules of the five countries |
| [`browser/`](browser) | the engine in WebAssembly |
| [`lab/`](lab) | the code that makes positions and trains a network |
| [`docs/`](docs) | [Training](docs/TRAINING.md) · [Results](docs/RESULTS.md) · [Browser](docs/BROWSER.md) |

**What is not here:** the training positions, the exact sequence of steps and all our settings, and the code that connects the opposing engines. This repository lets you use the networks and train others, not rebuild these ones exactly. Draughts on 100 squares is still in training.

## Thanks to

This work builds on [grok-rs/draughts](https://github.com/grok-rs/draughts) (MIT): the engine, the training code, and champions 1 and 5, which helped our networks. [Marcher](https://github.com/Stermere/Checkers-Engine) (MIT) helped England. The other engines named here only served to measure strength. Everything is in [CREDITS.md](CREDITS.md).

## Licence

[MIT](LICENSE), networks included.
