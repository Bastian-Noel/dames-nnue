# Dames NNUE

*[English version](README.md)*

De petits cerveaux pour jouer aux dames avec les règles de sept pays, et les moteurs qui les font tourner : cinq sur 64 cases, International et France sur 100 cases. Un cerveau pèse **36 Ko** sur 64 cases et **56 Ko** sur 100.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/fr/elo-dark.svg">
  <img src="images/fr/elo-light.svg" alt="Elo de nos cerveaux face aux moteurs publics. Russie : +221 contre KestoG, +168 contre Kallisto. Brésil : +140 contre Kallisto, −6 contre Soberana. France : +84 contre Scan. International : +76 contre Scan. Angleterre : +10 contre Marcher, +5 contre Checkers System Tal. Italie : −1 contre KingsRow.">
</picture>

## Les choix qui comptent

| Choix | Valeur | Pourquoi |
|---|---|---|
| Taille du cerveau | **128** de large, 18 054 nombres (27 784 sur 100 cases) | 256 n'a pas donné de gain sûr et calcule moins vite |
| Poids du fichier | **36 224 octets** (55 680 sur 100 cases) | se charge tout de suite, même sur téléphone |
| Un cerveau par pays | 7 fichiers, France et International ont le même | les règles changent la valeur des positions |
| Temps d'apprentissage | **43 min à 1 h 37** de RTX 5070 par pays | plusieurs étapes de 12 ou 18 min, avec 4 élèves à chaque fois |
| Temps total | **1 h 05 à 2 h 50** par pays, sur un serveur loué | parties, apprentissage et matchs compris |
| Positions apprises | 20 à 100 millions à la fois | tirées de parties entre programmes, aucune partie humaine |
| Temps de jeu des tests | 20 ms par coup | environ 19 demi-coups d'avance, 15 sur 100 cases |
| Pour remplacer un champion | gain plus grand que la marge, sur 2 000 parties | évite de garder un coup de chance |

## Les cerveaux

| Pays | Fichier | Contre le moteur sans cerveau | Face à un moteur public |
|---|---|---|---|
| Russie | [`russia.bin`](models/russia.bin) | +213 ± 15 | devant KestoG 1.4 et Kallisto 4 |
| Brésil | [`brazil.bin`](models/brazil.bin) | +201 ± 15 | presque à égalité avec Soberana, devant Kallisto 4 |
| Espagne | [`spain.bin`](models/spain.bin) | +262 ± 16 | pas encore testé |
| Angleterre | [`england.bin`](models/england.bin) | +164 ± 14, puis +73 ± 7 sur cette version | juste devant Marcher, égalité avec Checkers System Tal |
| Italie | [`italy.bin`](models/italy.bin) | +246 ± 17 | égalité avec KingsRow |
| **International**, 100 cases | [`international.bin`](models/international.bin) | plus de +557, puis +14 ± 6 | devant Scan 3.1, en parties rapides |
| **France**, 100 cases | [`france.bin`](models/france.bin) | même cerveau qu'International | devant Scan 3.1, en parties rapides |

L'Elo compare ici des programmes entre eux. Ce n'est pas un classement humain. Détails et limites, en anglais : [Résultats](docs/RESULTS.md).

## Essayer

Il faut [Rust](https://rustup.rs) 1.100 ou plus récent. Pour l'Italie :

```
cargo build --release --features italy --manifest-path shashki/Cargo.toml
./shashki/target/release/shashki
```

Puis, dans le programme :

```
setoption name EvalFile value models/italy.bin
position startpos moves c3-d4
go movetime 1000
```

Les autres pays : `--features brazil`, `spain` ou `england`. Sans option, ce sont les règles russes. **Le cerveau et l'option doivent être du même pays.**

Les dames internationales ont leur propre moteur, qui sert aussi pour la France, avec les mêmes règles :

```
cargo build --release --manifest-path international/Cargo.toml
./international/target/release/draughts10
```

```
setoption name EvalFile value models/international.bin
position startpos moves 32-28
go movetime 1000
```

Pour une page web, voir [Dans le navigateur](docs/BROWSER.md).

## Comment ça marche

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/fr/network-dark.svg">
  <img src="images/fr/network-light.svg" alt="Le plateau donne 128 entrées, puis deux fois 128 sommes, un carré borné, et une note.">
</picture>

Le dessin montre 64 cases. Sur 100 cases, il y a 200 entrées et 8 jeux de poids.

Le moteur essaie les coups et leurs réponses. Au bout de chaque suite, le cerveau dit qui est le mieux placé. Il apprend par tours :

```mermaid
flowchart LR
  A[Le champion joue<br>contre lui-même] --> B[4 élèves<br>apprennent]
  B --> C[Le meilleur affronte<br>le champion, 2 000 parties]
  C -->|gain sûr| D[Il devient<br>champion]
  D --> A
  C -->|pas de gain sûr| E[Fini]
```

## Ce qu'il y a ici

| Dossier | Contenu |
|---|---|
| [`models/`](models) | les cerveaux des sept pays |
| [`shashki/`](shashki) | le moteur pour 64 cases, avec les règles des cinq pays |
| [`international/`](international) | le moteur pour 100 cases, et son code d'entraînement |
| [`browser/`](browser) | le moteur pour 64 cases en WebAssembly |
| [`lab/`](lab) | le code qui crée les positions et entraîne un cerveau |
| [`docs/`](docs) | [Entraînement](docs/TRAINING.md) · [Résultats](docs/RESULTS.md) · [Navigateur](docs/BROWSER.md) |

**Ce qui n'y est pas :** les positions d'entraînement, l'enchaînement exact des étapes et tous nos réglages, et le code qui branche les moteurs adverses. Ce dépôt permet d'utiliser les cerveaux et d'en entraîner d'autres, pas de refaire ceux-ci à l'identique.

## Merci à

Ce travail part de [grok-rs/draughts](https://github.com/grok-rs/draughts) (MIT) : le moteur, le code d'entraînement et les champions 1 et 5, qui ont aidé nos cerveaux. [Marcher](https://github.com/Stermere/Checkers-Engine) (MIT) a aidé l'Angleterre. **International a appris sur des parties et des notes de [Scan](https://github.com/rhalbersma/scan)**, de Fabien Letouzey, le moteur auquel il est ensuite comparé. Les autres moteurs cités ont seulement servi à mesurer le niveau. Tout est, en anglais, dans [CREDITS.md](CREDITS.md).

## Licence

[MIT](LICENSE), cerveaux compris. Ce dépôt ne contient ni code ni poids de Scan.
