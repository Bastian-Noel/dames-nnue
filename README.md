# Dames NNUE

Cinq petits cerveaux pour jouer aux dames sur 64 cases, un par pays, et le moteur qui les fait tourner. Chaque cerveau pèse **36 Ko** et joue aussi dans un navigateur.

*Five small neural networks (NNUE, 36 KB each) for Russian, Brazilian, Spanish, English and Italian draughts, with their engine. MIT.*

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/elo-sombre.svg">
  <img src="images/elo-clair.svg" alt="Elo de nos cerveaux face aux moteurs publics. Russie : +221 contre KestoG, +168 contre Kallisto. Brésil : +140 contre Kallisto, −6 contre Soberana. Italie : −1 contre KingsRow. Angleterre : −64 contre Checkers System Tal.">
</picture>

## Les choix qui comptent

| Choix | Valeur | Pourquoi |
|---|---|---|
| Taille du cerveau | **128** de large, 18 054 nombres | 256 n'a pas donné de gain sûr et calcule moins vite |
| Poids du fichier | **36 224 octets** | se charge tout de suite, même sur téléphone |
| Un cerveau par pays | 5 fichiers | les règles changent la valeur des positions |
| Temps d'apprentissage | **43 min à 1 h 37** de RTX 5070 par pays | plusieurs étapes de 12 ou 18 min, avec 4 élèves à chaque fois |
| Temps total | **1 h 05 à 2 h 50** par pays, sur un serveur loué | parties, apprentissage et matchs compris |
| Positions apprises | 20 à 100 millions à la fois | tirées de parties entre programmes, aucune partie humaine |
| Temps de jeu des tests | 20 ms par coup | environ 19 demi-coups d'avance |
| Pour remplacer un champion | gain plus grand que la marge, sur 2 000 parties | évite de garder un coup de chance |

## Les cerveaux

| Pays | Fichier | Contre le moteur sans cerveau | Face à un moteur public |
|---|---|---|---|
| Russie | [`russie.bin`](modeles/russie.bin) | +213 ± 15 | devant KestoG 1.4 et Kallisto 4 |
| Brésil | [`bresil.bin`](modeles/bresil.bin) | +201 ± 15 | presque à égalité avec Soberana, devant Kallisto 4 |
| Espagne | [`espagne.bin`](modeles/espagne.bin) | +262 ± 16 | pas encore testé |
| Angleterre | [`angleterre.bin`](modeles/angleterre.bin) | +164 ± 14, puis +73 ± 7 sur cette version | derrière Checkers System Tal, à remesurer |
| Italie | [`italie.bin`](modeles/italie.bin) | +246 ± 17 | égalité avec KingsRow |

L'Elo compare ici des programmes entre eux. Ce n'est pas un classement humain. Détails et limites : [Résultats](docs/RESULTATS.md).

## Essayer

Il faut [Rust](https://rustup.rs) 1.100 ou plus récent. Pour l'Italie :

```
cargo build --release --features italie --manifest-path shashki/Cargo.toml
./shashki/target/release/shashki
```

Puis, dans le programme :

```
setoption name EvalFile value modeles/italie.bin
position startpos moves c3-d4
go movetime 1000
```

Les autres pays : `--features bresil`, `espagne` ou `angleterre`. Sans option, ce sont les règles russes. **Le cerveau et l'option doivent être du même pays.** Pour une page web, voir [Dans le navigateur](docs/NAVIGATEUR.md).

## Comment ça marche

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/cerveau-sombre.svg">
  <img src="images/cerveau-clair.svg" alt="Le plateau donne 128 entrées, puis deux fois 128 sommes, un carré borné, et une note.">
</picture>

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
| [`modeles/`](modeles) | les cinq cerveaux |
| [`shashki/`](shashki) | le moteur, avec les règles des cinq pays |
| [`navigateur/`](navigateur) | le moteur en WebAssembly |
| [`lab/`](lab) | le code qui crée les positions et entraîne un cerveau |
| [`docs/`](docs) | [Entraînement](docs/ENTRAINEMENT.md) · [Résultats](docs/RESULTATS.md) · [Navigateur](docs/NAVIGATEUR.md) |

**Ce qui n'y est pas :** les positions d'entraînement, l'enchaînement exact des étapes et tous nos réglages, et le code qui branche les moteurs adverses. Ce dépôt permet d'utiliser les cerveaux et d'en entraîner d'autres, pas de refaire ceux-ci à l'identique. Les dames sur 100 cases sont encore en entraînement.

## Merci à

Ce travail part de [grok-rs/draughts](https://github.com/grok-rs/draughts) (MIT) : le moteur, le code d'entraînement et les champions 1 et 5, qui ont aidé nos cerveaux. [Marcher](https://github.com/Stermere/Checkers-Engine) (MIT) a aidé l'Angleterre. Les autres moteurs cités ont seulement servi à mesurer le niveau. Tout est dans [CREDITS.md](CREDITS.md).

## Licence

[MIT](LICENSE), cerveaux compris.
