# Entraînement

## D'où vient chaque cerveau

```mermaid
flowchart TD
  C1[Champion 1<br>grok-rs, MIT] --> R[Russie]
  C5[Champion 5<br>grok-rs, MIT] -.aide.-> R
  C5 -.aide.-> B[Brésil]
  Z1[De zéro] --> B
  B --> E[Espagne]
  Z2[De zéro] --> A[Angleterre]
  A --> I[Italie]
  M[Marcher, MIT] -.aide.-> A
```

Trait plein : le cerveau de départ. Pointillé : un programme plus fort dont les parties ou les notes ont servi d'exemples. L'Italie est partie de la première version anglaise, d'avant l'aide de Marcher.

## Les grandes étapes

| Étape | Matériel | Durée |
|---|---|---|
| 20 millions de positions, 5 000 positions calculées par coup | 88 fils de processeur | 2 à 5 min |
| 4 élèves apprennent ensemble | 1 RTX 5070 | 12 ou 18 min |
| Match de 2 000 parties, 20 ms par coup | 20 cœurs | 3 à 5 min |

Trois élèves partent du champion, plus ou moins vite, et un repart de zéro. On garde celui qui se trompe le moins sur des positions mises de côté, puis il joue le match.

## Le temps par pays

Étapes sans gain comprises. Le temps total va de la première partie au dernier match. Les pays se partageaient le même serveur (128 fils, 6 RTX 5070) : seul, un pays irait plus vite.

| Pays | Étapes d'apprentissage | Temps de carte graphique | Temps total |
|---|---|---|---|
| Russie | 18 + 12 + 12 min | 43 min | 1 h 05 |
| Brésil | 18 + 12 + 12 min | 43 min | 1 h 30 |
| Espagne | 18 + 12 + 12 min | 43 min | 2 h |
| Italie | 4 × 12 min | 49 min | 1 h 40 |
| Angleterre | 2 × 12 min, puis 4 × 18 min en même temps | 1 h 37 | 2 h 50 |

Ne sont pas comptés : la première version du Brésil, faite avant sur un PC, et les cerveaux qui ont servi de départ aux autres pays.

## Ce que chaque tour a donné

Gain contre le champion précédent, sur 2 000 parties.

| Pays | Premier élève | Tour 1 | Tour 2 | Tour 3 |
|---|---|---|---|---|
| Russie | +29 ± 7 | **+17 ± 6** | −3 ± 5, arrêt | |
| Brésil | +3 ± 5, écarté | **+19 ± 5** | −8 ± 5, arrêt | |
| Espagne | +73 ± 6 | **+9 ± 5** | +3 ± 4, arrêt | |
| Italie | +115 ± 8 | +35 ± 7 | **+23 ± 7** | −11 ± 6, arrêt |
| Angleterre | +180 ± 11, contre la formule | 0 ± 7, arrêt | | |
| Angleterre, avec Marcher | | **+73 ± 7** | | |

En gras, le cerveau publié. La formule est l'évaluation écrite à la main du moteur, sans cerveau.

## Ce que nous avons appris

- **Le premier tour rapporte presque tout.** Au troisième, il n'y a plus de gain sûr.
- **Partir d'un pays voisin marche bien** : l'Espagne est partie du Brésil, l'Italie de l'Angleterre.
- **Plus gros n'est pas mieux** : à 256 de large, le cerveau juge mieux mais le moteur calcule environ 10 % de positions en moins.
- **Apprendre 12 min au lieu de 6 aide à peine** : +5 ± 4,5 Elo, mesuré au Brésil.
- **Un professeur débloque un pays arrêté** : l'Angleterre ne progressait plus seule. Le meilleur élève a appris d'un mélange de ses propres notes et de celles du professeur.

## Entraîner le vôtre

Il faut Rust, Python 3.11 ou plus récent avec `numpy` et `torch`, et une carte graphique NVIDIA. Pour le Brésil, depuis la racine :

```
cargo build --release --features bresil --manifest-path lab/selfplay/Cargo.toml
./lab/selfplay/target/release/selfplay generate --out positions.bin --positions 20000000 --nodes 5000 --threads 16 --seed 1 --visited 1
```

Puis écrivez `donnees.json` :

```json
{ "tour1": ["positions.bin"] }
```

```
python lab/recipe.py --data donnees.json --out nouveau.bin --seconds 720
```

`--network modeles/bresil.bin` fait jouer un cerveau à la place de la formule. Les réglages de `recipe.py` sont ceux du projet d'origine, pas la liste complète des nôtres.

Pour comparer deux cerveaux :

```
shashki arena --engine shashki --engine shashki --option1 EvalFile=nouveau.bin --option2 EvalFile=ancien.bin --movetime 20 --games 2000 --random-plies 8
```
