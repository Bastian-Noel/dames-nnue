# Training

## Where each network comes from

```mermaid
flowchart TD
  C1[Champion 1<br>grok-rs, MIT] --> R[Russia]
  C5[Champion 5<br>grok-rs, MIT] -.helps.-> R
  C5 -.helps.-> B[Brazil]
  Z1[From scratch] --> B
  B --> E[Spain]
  Z2[From scratch] --> A[England]
  A --> I[Italy]
  M[Marcher, MIT] -.helps.-> A
  Z3[From scratch] --> N[International]
  S[Scan, GPL-3] -.teaches.-> N
```

Solid line: the network it started from. Dotted line: a stronger program whose games or scores served as examples. Italy started from the first English version, before the help of Marcher. International learned from games played by Scan and from our own games scored by Scan. France started from International, and its student brought no certain gain: it keeps the same network.

## The main steps

| Step | Hardware | Time |
|---|---|---|
| 20 million positions, 5,000 positions searched per move | 88 processor threads | 2 to 5 min |
| 4 students learn together | 1 RTX 5070 | 12 or 18 min |
| Match of 2,000 games, 20 ms per move | 20 cores | 3 to 5 min |

Three students start from the champion, some learning faster than others, and one starts from scratch. We keep the one that errs least on positions set aside, and it plays the match.

## Time per country

Steps without a gain are included. The total time runs from the first game to the last match. England then had one more round with Marcher that brought nothing, not counted here. The countries shared one server (128 threads, 6 RTX 5070): alone, a country would be faster.

| Country | Learning steps | Graphics card time | Total time |
|---|---|---|---|
| Russia | 18 + 12 + 12 min | 43 min | 1 h 05 |
| Brazil | 18 + 12 + 12 min | 43 min | 1 h 30 |
| Spain | 18 + 12 + 12 min | 43 min | 2 h |
| Italy | 4 × 12 min | 49 min | 1 h 40 |
| England | 2 × 12 min, then 4 × 18 min at the same time | 1 h 37 | 2 h 50 |
| International | 18 min, then 3 × 18 min at the same time | 1 h 13 | 1 h 30 |

Not counted: the first Brazilian version, made earlier on a PC, and the networks that other countries started from.

## What each round gave

Gain over the previous champion, over 2,000 games.

| Country | First student | Round 1 | Round 2 | Round 3 |
|---|---|---|---|---|
| Russia | +29 ± 7 | **+17 ± 6** | −3 ± 5, stop | |
| Brazil | +3 ± 5, dropped | **+19 ± 5** | −8 ± 5, stop | |
| Spain | +73 ± 6 | **+9 ± 5** | +3 ± 4, stop | |
| Italy | +115 ± 8 | +35 ± 7 | **+23 ± 7** | −11 ± 6, stop |
| England | +180 ± 11, against the formula | 0 ± 7, stop | | |
| England, with Marcher | | **+73 ± 7** | −1 ± 6, stop | |
| International, with Scan | more than +557, against the formula | **+14 ± 6** | not played | |
| France, with Scan | starts from International | +2 ± 5, stop | | |

In bold, the published network. The formula is the engine's hand-written evaluation, without a network.

## What we learned

- **Gains stop quickly.** After one or two winning rounds, the next one brings nothing certain.
- **Starting from a neighbouring country works well**: Spain started from Brazil, Italy from England.
- **Larger is not better**: at 256 wide the network judges better, but the engine searches about 10% fewer positions.
- **Learning for 12 min instead of 6 barely helps**: +5 ± 4.5 Elo, measured on Brazil.
- **A teacher unblocks a country that has stopped**: England no longer improved alone. The best student learned from a mix of its own scores and those of the teacher.
- **A student can pass its teacher**: International learned from Scan and beats it at 20 and 100 ms per move.

## Train your own

You need Rust, Python 3.11 or later with `numpy` and `torch`, and an NVIDIA graphics card. For Brazil, from the root:

```
cargo build --release --features brazil --manifest-path lab/selfplay/Cargo.toml
./lab/selfplay/target/release/selfplay generate --out positions.bin --positions 20000000 --nodes 5000 --threads 16 --seed 1 --visited 1
```

Then write `data.json`:

```json
{ "round1": ["positions.bin"] }
```

```
python lab/recipe.py --data data.json --out new.bin --seconds 720
```

`--network models/brazil.bin` makes a network play instead of the formula. The settings in `recipe.py` are those of the original project, not the full list of ours.

For 100 squares, the same steps with the code in `international/`:

```
cargo build --release --features visited --manifest-path international/Cargo.toml
./international/target/release/selfplay10 generate --out positions.bin --positions 20000000 --nodes 5000 --threads 16 --seed 1 --visited 1
python international/lab/recipe.py --data data.json --out new.bin --seconds 1080
```

To compare two networks:

```
shashki arena --engine shashki --engine shashki --option1 EvalFile=new.bin --option2 EvalFile=old.bin --movetime 20 --games 2000 --random-plies 8
```
