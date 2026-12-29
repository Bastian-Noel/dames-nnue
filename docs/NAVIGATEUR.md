# Dans le navigateur

Le moteur se compile en un petit module WebAssembly. Le cerveau est un fichier à part, donné par la page.

```
rustup target add wasm32-unknown-unknown
cd navigateur
cargo build --release --features italie --target wasm32-unknown-unknown
node essai.mjs target/wasm32-unknown-unknown/release/dames.wasm ../modeles/italie.bin
```

Compilez bien depuis `navigateur/` : c'est là que se trouve le réglage des instructions rapides (SIMD). Sans lui, le moteur est nettement plus lent.

| Fonction | Rôle |
|---|---|
| `reserve(n)` | rend l'adresse de `n` octets à remplir |
| `cerveau()` | lit ces octets comme un cerveau, rend 1 s'il est lisible |
| `joue(noeuds)` | lit une position puis les coups joués, un par ligne, et rend la longueur de la réponse |
| `reponse()` | adresse de la réponse : coup, note, profondeur, positions vues, coups légaux |

[`essai.mjs`](../navigateur/essai.mjs) montre le tout en 50 lignes. `joue` occupe le fil qui l'appelle : dans une page, mettez-le dans un Web Worker.

**Régler la force :** baissez `noeuds`. Sur un PC (Ryzen 7 7700, Node), 100 000 positions prennent 21 ms et 500 000 en prennent 136. Les téléphones n'ont pas encore été mesurés.

## Le format d'un cerveau

Petit-boutiste, 36 224 octets.

| Partie | Contenu |
|---|---|
| En-tête, 64 octets | `SHNN0001`, puis 128 entrées, 128 de large, 6 jeux de sortie |
| Colonnes | 128 × 128 entiers de 16 bits, échelle 181 |
| Biais | 128 entiers de 16 bits, échelle 181 |
| Sortie | 6 × 2 × 128 entiers de 16 bits, échelle 128 |
| Biais de sortie | 6 entiers de 32 bits |
