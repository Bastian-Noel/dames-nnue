# Résultats

Mesures du 29 décembre 2026. Un fil de calcul, 16 Mo de mémoire de notre côté, 8 premiers demi-coups au hasard, chaque ouverture jouée deux fois en échangeant les camps. Notre moteur joue sans livre d'ouvertures ni tables de finales. La marge est à 95 %.

## Contre les moteurs publics

| Pays | Adversaire | Temps | Parties | Gagnées / nulles / perdues | Elo |
|---|---|---|---|---|---|
| Russie | KestoG 1.4 | 20 ms | 2 000 | 1 164 / 795 / 41 | **+221 ± 11** |
| Russie | KestoG 1.4 | 100 ms | 600 | 275 / 311 / 14 | **+162 ± 16** |
| Russie | Kallisto 4 | 100 ms | 600 | 297 / 276 / 27 | **+168 ± 17** |
| Brésil | Kallisto 4 | 100 ms | 600 | 255 / 319 / 26 | **+140 ± 17** |
| Brésil | Soberana | 20 ms | 2 000 | 150 / 1 667 / 183 | −6 ± 5 |
| Brésil | Soberana | 100 ms | 600 | 34 / 531 / 35 | −1 ± 7 |
| Italie | KingsRow | 20 ms | 2 000 | 222 / 1 550 / 228 | −1 ± 6 |
| Angleterre, version précédente | Checkers System Tal | 20 ms | 2 000 | 262 / 1 114 / 624 | −64 ± 8 |
| Angleterre, version précédente | Checkers System Tal | 100 ms | 600 | 66 / 369 / 165 | −58 ± 12 |

L'Angleterre publiée ici bat cette version précédente de **+73 ± 7** Elo. Elle n'a pas encore rejoué contre Tal.

## Contre le champion 5

Le champion 5 de grok-rs est un cerveau de 2,4 Mo, entraîné pour les règles russes. Il joue ici dans le même moteur, à 20 ms par coup, 1 000 parties.

| Pays | Elo de notre cerveau de 36 Ko |
|---|---|
| Russie | −25 ± 7 |
| Brésil | −29 ± 7 |
| Espagne | +92 ± 10 |
| Italie | +262 ± 17, simple repère : ses dames ne volent pas |

## À savoir avant de comparer

- **Temps réel.** Le temps demandé est le même, mais Tal n'a utilisé que 13,5 ms sur 20 et KingsRow 17,4 ms, contre 20 pour nous.
- **Kallisto** ne sait pas jouer en moins de 90 ms environ. Il s'est arrêté tout seul dans 12 parties sur 1 200, comptées nulles ici.
- **Soberana** arrête parfois une partie qu'elle juge nulle : 11 parties à 20 ms et 5 à 100 ms, comptées nulles ici.
- **KestoG et Kallisto** datent de 2007 et 2008. Les moteurs russes les plus récents n'ont pas été testés.
- **KingsRow** a joué sur un autre ordinateur que les autres. Nous n'avons pas vérifié s'il utilisait un livre ou des tables.
- **L'Espagne** n'a affronté aucun moteur public.
- Aucun match contre des humains.

## Les règles

Les coups du moteur ont été comparés à ceux d'un programme de règles écrit à part : tous les débuts de partie jusqu'à 8 demi-coups et 600 positions au hasard par pays. **0 écart.**

| Pays | Prise obligatoire | Pion qui prend en arrière | Dame |
|---|---|---|---|
| Russie | au choix | oui | volante |
| Brésil | la plus longue | oui | volante |
| Espagne | la plus longue, puis le plus de dames | non | volante |
| Angleterre | au choix | non | une case |
| Italie | la plus longue, puis d'autres priorités | non, et jamais une dame | une case |
