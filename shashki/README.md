# Le moteur

Copie modifiée de `shashki`, de [grok-rs/draughts](https://github.com/grok-rs/draughts) (MIT), version `65e90f5`. Nous avons ajouté les règles du Brésil, de l'Espagne, de l'Angleterre et de l'Italie, avec leurs tests.

| Option de compilation | Règles |
|---|---|
| aucune | Russie |
| `--features bresil` | Brésil |
| `--features espagne` | Espagne |
| `--features angleterre` | Angleterre |
| `--features italie` | Italie |

Une seule option à la fois.

**Vitesse.** Compilez depuis la racine du dépôt : `.cargo/config.toml` y active les instructions rapides de votre processeur. Sans elles, le moteur affiche « no vector instructions » et devient lent avec un cerveau. Un programme compilé ainsi peut ne pas marcher sur un processeur plus ancien.

**Tests.** `cargo test --manifest-path shashki/Cargo.toml`, avec l'option du pays. Les tests écrits pour les règles russes sont ignorés pour les pays où ils ne valent pas.
