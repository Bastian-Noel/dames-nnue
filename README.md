# Draughts NNUE

*[Version française](README.fr.md)*

Small neural networks that play draughts (checkers) under the rules of seven countries, and the engines that run them: five on 64 squares, International and France on 100 squares. The networks weigh **36 KB** on 64 squares and **56 KB** on 100.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/elo-dark.svg">
  <img src="images/elo-light.svg" alt="Elo of our networks against public engines. Russia: +221 against KestoG, +168 against Kallisto. Brazil: +140 against Kallisto, −6 against Soberana. France: +84 against Scan. International: +76 against Scan. England: +10 against Marcher, +5 against Checkers System Tal. Italy: −1 against KingsRow.">
</picture>

## The choices that matter

| Choice | Value | Why |
|---|---|---|
| Network size | **128** wide, 18,054 numbers (27,784 on 100 squares) | 256 gave no certain gain and runs slower |
| File size | **36,224 bytes** (55,680 on 100 squares) | loads at once, even on a phone |
| One network per country | 7 files, France and International are the same | the rules change what a position is worth |
| Learning time | **43 min to 1 h 37** of RTX 5070 per country | several steps of 12 or 18 min, with 4 students each time |
| Total time | **1 h 05 to 2 h 50** per country, on a rented server | games, learning and matches included |
| Positions learned | 20 to 100 million at a time | from games between programs, no human games |
| Thinking time in tests | 20 ms per move | about 19 plies deep, 15 on 100 squares |
| To replace a champion | a gain larger than the margin, over 2,000 games | so that luck alone is rarely kept |

## The networks

| Country | File | Against the engine without a network | Against a public engine |
|---|---|---|---|
| Russia | [`russia.bin`](models/russia.bin) | +213 ± 15 | ahead of KestoG 1.4 and Kallisto 4 |
| Brazil | [`brazil.bin`](models/brazil.bin) | +201 ± 15 | almost level with Soberana, ahead of Kallisto 4 |
| Spain | [`spain.bin`](models/spain.bin) | +262 ± 16 | not tested yet |
| England | [`england.bin`](models/england.bin) | +164 ± 14, then +73 ± 7 over that version | just ahead of Marcher, level with Checkers System Tal |
| Italy | [`italy.bin`](models/italy.bin) | +246 ± 17 | level with KingsRow |
| **International**, 100 squares | [`international.bin`](models/international.bin) | more than +557, then +14 ± 6 | ahead of Scan 3.1, at fast time controls |
| **France**, 100 squares | [`france.bin`](models/france.bin) | same network as International | ahead of Scan 3.1, at fast time controls |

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

Other countries: `--features brazil`, `spain` or `england`. With no feature, the rules are Russian. **The network and the feature must be of the same country.**

International draughts has an engine of its own, which also serves for France, with the same rules:

```
cargo build --release --manifest-path international/Cargo.toml
./international/target/release/draughts10
```

```
setoption name EvalFile value models/international.bin
position startpos moves 32-28
go movetime 1000
```

For a web page, see [In the browser](docs/BROWSER.md).

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/network-dark.svg">
  <img src="images/network-light.svg" alt="The board gives 128 inputs, then two times 128 sums, a clipped square, and one score.">
</picture>

The figure shows 64 squares. On 100 squares there are 200 inputs and 8 sets of weights.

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
| [`models/`](models) | the networks of the seven countries |
| [`shashki/`](shashki) | the engine for 64 squares, with the rules of the five countries |
| [`international/`](international) | the engine for 100 squares, and its training code |
| [`browser/`](browser) | the engine for 64 squares in WebAssembly |
| [`lab/`](lab) | the code that makes positions and trains a network |
| [`docs/`](docs) | [Training](docs/TRAINING.md) · [Results](docs/RESULTS.md) · [Browser](docs/BROWSER.md) |

**What is not here:** the training positions, the exact sequence of steps and all our settings, and the code that connects the opposing engines. This repository lets you use the networks and train others, not rebuild these ones exactly.

## Thanks to

This work builds on [grok-rs/draughts](https://github.com/grok-rs/draughts) (MIT): the engine, the training code, and champions 1 and 5, which helped our networks. [Marcher](https://github.com/Stermere/Checkers-Engine) (MIT) helped England. **International learned from games and scores of [Scan](https://github.com/rhalbersma/scan)** by Fabien Letouzey, the engine it is then measured against. The other engines named here only served to measure strength. Everything is in [CREDITS.md](CREDITS.md).

## Licence

[MIT](LICENSE), networks included. No code and no weights of Scan are in this repository.
