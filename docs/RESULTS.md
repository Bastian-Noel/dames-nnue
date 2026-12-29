# Results

Measured on 29 December 2026. One thread, 16 MB of memory on our side, the first 8 plies at random, each opening played twice with sides swapped. Our engine plays without an opening book or endgame tables. Margins are at 95%.

## Against public engines

| Country | Opponent | Time | Games | Won / drawn / lost | Elo |
|---|---|---|---|---|---|
| Russia | KestoG 1.4 | 20 ms | 2,000 | 1,164 / 795 / 41 | **+221 ± 11** |
| Russia | KestoG 1.4 | 100 ms | 600 | 275 / 311 / 14 | **+162 ± 16** |
| Russia | Kallisto 4 | 100 ms | 600 | 297 / 276 / 27 | **+168 ± 17** |
| Brazil | Kallisto 4 | 100 ms | 600 | 255 / 319 / 26 | **+140 ± 17** |
| Brazil | Soberana | 20 ms | 2,000 | 150 / 1,667 / 183 | −6 ± 5 |
| Brazil | Soberana | 100 ms | 600 | 34 / 531 / 35 | −1 ± 7 |
| Italy | KingsRow | 20 ms | 2,000 | 222 / 1,550 / 228 | −1 ± 6 |
| England | Marcher | 20 ms | 2,000 | 296 / 1,463 / 241 | **+10 ± 6** |
| England | Checkers System Tal | 20 ms | 2,000 | 383 / 1,265 / 352 | +5 ± 7 |
| International | Scan 3.1 | 20 ms | 1,000 | 244 / 726 / 30 | **+76 ± 11** |
| International, other openings | Scan 3.1 | 20 ms | 1,000 | 266 / 698 / 36 | **+81 ± 10** |
| International | Scan 3.1 | 100 ms | 600 | 100 / 491 / 9 | **+53 ± 11** |
| France, same network, other openings | Scan 3.1 | 20 ms | 1,000 | 280 / 677 / 43 | **+84 ± 12** |
| France, same network, other openings | Scan 3.1 | 100 ms | 600 | 87 / 495 / 18 | **+40 ± 11** |
| England, previous version | Checkers System Tal | 20 ms | 2,000 | 262 / 1,114 / 624 | −64 ± 8 |
| England, previous version | Checkers System Tal | 100 ms | 600 | 66 / 369 / 165 | −58 ± 12 |

The English network published here beats that previous version by **+73 ± 7** Elo. At 100 ms, only the previous version has met Tal.

Marcher and Scan are also the teachers of England and International: these two networks learned from them, see [Training](TRAINING.md).

## Against champion 5

Champion 5 of grok-rs is a network of 2.4 MB, trained for Russian rules. Here it plays in the same engine, at 20 ms per move, over 1,000 games.

| Country | Elo of our 36 KB network |
|---|---|
| Russia | −25 ± 7 |
| Brazil | −29 ± 7 |
| Spain | +92 ± 10 |
| Italy | +262 ± 17, a rough reference only: it learned with flying kings |

## Before you compare

- **Real time.** The time asked for is the same, but Tal used only 13.7 ms of the 20, Scan 16.7 ms, KingsRow 17.4 ms and Marcher 18.3 ms, against 20 for us. At 100 ms, Scan used 85 ms.
- **Scan** played on one thread, without its opening book or its endgame tables, through an adapter of ours that makes it read the clock more often. The gap shrinks when both have more time: these matches say nothing about slow games.
- **Kallisto** cannot play in less than about 90 ms. It stopped by itself in 12 games out of 1,200, counted as draws here.
- **Soberana** sometimes ends a game that it considers drawn: 11 games at 20 ms and 5 at 100 ms, counted as draws here.
- **KestoG and Kallisto** date from 2007 and 2008. The most recent Russian engines were not tested.
- **KingsRow** played on a different computer from the others. We did not check whether it used a book or tables.
- **Spain** has not met any public engine.
- No match against humans.

## The rules

The engine's moves were compared with those of a separately written rules program: every opening line up to 8 plies, and 600 random positions per country. **0 differences.** For 100 squares, the moves were compared with those of Scan on 300,000 positions: **0 differences** too.

| Country | Mandatory capture | Man captures backwards | King |
|---|---|---|---|
| Russia | free choice | yes | flying |
| Brazil | the longest | yes | flying |
| Spain | the longest, then the most kings | no | flying |
| England | free choice | no | one square |
| Italy | the longest, then other priorities | no, and never a king | one square |
| International and France, 100 squares | the longest | yes | flying |
