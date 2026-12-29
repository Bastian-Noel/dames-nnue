# Credits

## What helped to build the networks

| Project | Licence | Role |
|---|---|---|
| [grok-rs/draughts](https://github.com/grok-rs/draughts), version `65e90f5` | MIT | the `shashki` engine and the code in `lab/`, which we modified |
| Champion 1, same project | MIT | starting network for Russia |
| Champion 5, same project | MIT | played example games for Russia and Brazil |
| [Public positions](https://www.kaggle.com/datasets/dromix/russian-draughts-self-play-positions), same project | MIT | part of the positions learned by Russia |
| [Marcher](https://github.com/Stermere/Checkers-Engine), Collin Kees | MIT | scored positions for England |
| [Scan 3.1](https://github.com/rhalbersma/scan), Fabien Letouzey | GPL-3 | teacher of International: its games, and its scores of our positions |

Our changes to the engine: the rules of Brazil, Spain, England and Italy, and their tests. To the training code: starting again from an existing network. The engine in `international/` is the same search and network carried over to 100 squares.

Scan ran as a separate program. None of its code, weights or games are in this repository, but International learned from it from the start.

## What only served to measure strength

No code, no score and no game from these engines went into the networks published here.

| Engine | Author | Country |
|---|---|---|
| [Soberana](https://github.com/JefteHub/soberana) | JefteHub | Brazil |
| [Checkers System Tal](https://github.com/Chris-Whittington-Chess/Checkers-System-Tal) | Chris Whittington | England |
| [KestoG 1.4](https://github.com/rhalbersma/kestog) | Kestutis Gasaitis | Russia |
| [Kallisto 4](https://igorkorshunov.narod.ru/Draughts/) | Igor Korshunov | Russia, Brazil |
| KingsRow, Italian version | Ed Gilbert | Italy |
