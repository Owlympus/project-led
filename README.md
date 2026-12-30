# project-led

**Une lampe barre connectée, façon Philips Hue, entièrement en Rust.**

Une bande LED **RGB + blanc chaud + blanc froid** glissée dans un tube acrylique, pilotée par un **ESP32-C6**. La lampe apparaît directement dans l'app **Maison** de l'iPhone grâce à **Matter**, sans pont ni app propriétaire. Chaque pixel est adressable, ce qui permet des dégradés et des animations.

![Rust](https://img.shields.io/badge/Rust-no__std-orange?logo=rust)
![ESP32-C6](https://img.shields.io/badge/ESP32--C6-RISC--V-blue)
![Matter](https://img.shields.io/badge/Matter-Wi--Fi-green)
![Licence](https://img.shields.io/badge/licence-MIT%20%2F%20Apache--2.0-blue)
![Statut](https://img.shields.io/badge/statut-fonctionne%20sur%20plaque%20d'essai-yellow)

> **Statut (décembre 2026) :** la lampe fonctionne sur une plaque d'essai. Elle est appairée avec l'app Maison, qui règle l'allumage, la luminosité, les couleurs et les blancs, et elle tourne seule sur son alimentation 12 V.
>
> **Encore à vérifier avec la bande :** les ambiances, les signaux d'état et le retour au dernier état après une coupure. **Encore à faire :** le boîtier et le circuit imprimé. Le détail est dans la [feuille de route](.claude/ROADMAP.md).

## Fonctionnalités

| | Fonctionnalité | Détail |
|---|---|---|
| 🏠 | **App Maison native** | Lampe Matter (*Extended Color Light*), appairée par QR code via Bluetooth ; l'iPhone lui transmet le Wi-Fi. |
| 🎨 | **Couleurs et blancs** | Luminosité, teinte et saturation, température de blanc de 3000 K à 6500 K, grâce aux deux LED blanches. |
| 🌅 | **Ambiances** | *Coucher de soleil*, *Aurore boréale*, *Feu de camp*, *Va-et-vient*, et un *Test des pixels* pour contrôler la bande : des dégradés et animations pixel par pixel, chacun pilotable comme un interrupteur dans l'app Maison (scènes, automatisations, Siri). |
| ✨ | **Transitions douces** | Fondus à l'allumage, entre deux couleurs et entre deux ambiances ; correction gamma. |
| 💾 | **Mémoire** | L'appairage et le dernier état sont gardés en flash : la lampe revient comme elle était après une coupure. |
| 👆 | **Bouton tactile** | Un appui allume ou éteint la lampe (l'app suit). Maintenu au démarrage, il efface l'appairage. |
| 🚦 | **Signaux d'état** | Vague rouge en attente d'appairage, aller-retour bleu une fois connectée, pixel qui clignote si le Wi-Fi est perdu. |

## Comment ça marche

```mermaid
flowchart LR
    iphone["📱 App Maison"] --> atv["Apple TV<br/>(concentrateur)"]
    atv -- "Matter sur Wi-Fi" --> fw

    subgraph c6["ESP32-C6"]
        fw["firmware<br/>Embassy + rs-matter"] --> core["led_core<br/>couleurs, ambiances,<br/>transitions"]
        core --> ws["ws2805<br/>pixels → bits SPI"]
        ws --> spi["SPI + DMA"]
    end

    spi --> strip["💡 Bande WS2805<br/>40 pixels RGBCCT"]
    btn["👆 Bouton TTP223"] --> fw
```

Le code est découpé pour que tout ce qui ne dépend pas du matériel soit **testable sur un ordinateur** :

| Crate | Rôle | Cible |
|---|---|---|
| [`led_core`](crates/core) | Couleurs (RGB, HSV), températures de blanc, transitions, état de la lampe, effets, ambiances et signaux d'état. | `no_std`, testé sur Mac |
| [`ws2805`](crates/ws2805) | Encodage des pixels de la bande WS2805 (5 canaux) en bits SPI, envoyés par DMA. | `no_std`, testé sur Mac |
| [`ota`](crates/ota) | Mises à jour par Wi-Fi : protocole d'envoi et signature. | `no_std`, testé sur Mac |
| [`updater`](crates/updater) | La commande qui envoie les mises à jour depuis l'ordinateur. | Mac |
| [`firmware`](crates/firmware) | Le programme de la puce : tâches Embassy, pile Matter, bande, bouton, sauvegarde en flash. | ESP32-C6 (`riscv32imac`) |

`led_core`, `ws2805` et `ota` ne connaissent ni la puce ni Matter : ils pourront resservir à d'autres projets.

## Matériel

| Élément | Choix |
|---|---|
| Microcontrôleur | ESP32-C6 (carte de dev Waveshare ESP32-C6-DEV-KIT-N8) |
| Bande | WS2805 RGBCCT, 12 V, 60 LEDs/m, 2 m par lampe (40 pixels de 3 LEDs) |
| Alimentation | 12 V 36 W pour la bande (bloc externe sur le cordon prévu pour la lampe finale), abaisseur LM2596 vers 5 V pour la carte |
| Signal | Adaptateur de niveau 74AHCT125 (3,3 V → 5 V) |
| Bouton | Capteur tactile TTP223 (optionnel) |
| Concentrateur | Apple TV 4K (Matter a besoin d'un concentrateur à la maison) |

Câblage, brochage et pièges à éviter : [HARDWARE.md](.claude/HARDWARE.md).

## Démarrer

Les tests de `led_core`, `ws2805`, `ota` et `updater` tournent sur n'importe quel ordinateur avec Rust, sans carte :

```bash
cargo test
```

Pour le firmware, il faut la cible RISC-V et `espflash` :

```bash
rustup target add riscv32imac-unknown-none-elf
cargo install espflash --locked
```

Ensuite, carte branchée en USB, cette commande compile, flashe et affiche les logs (avec le QR code d'appairage) :

```bash
cd crates/firmware
cargo run --release
```

Le guide complet est dans [docs/mise-en-route.md](docs/mise-en-route.md) : installation, flash de la carte, appairage avec l'app Maison, branchement de la bande.

## Limites connues

- **Lampe non certifiée** : elle utilise les certificats de test de Matter, l'app Maison affiche donc un avertissement à l'ajout.
- **Noms à changer à la main** : l'app Maison nomme la lampe et ses cinq ambiances « Lumière » à « Lumière 6 ».
- **Wi-Fi 2,4 GHz seulement** : l'ESP32-C6 ne capte pas le 5 GHz.

## Documentation du projet

- [Feuille de route](.claude/ROADMAP.md) : où en est le projet, ce qui reste à tester, les idées pour la suite.
- [Décisions d'architecture](.claude/decisions/README.md) : chaque choix structurant, avec son contexte et ses alternatives (ADR).
- [Matériel](.claude/HARDWARE.md) : nomenclature, câblage, protocole de la bande.
- [Historique des changements](.claude/CHANGELOG.md).

## Pourquoi ce projet

C'est un projet personnel, qui sert aussi à **apprendre Rust** sur un vrai cas concret, de l'embarqué `no_std` jusqu'à Matter. Le code est volontairement commenté pour expliquer les concepts au fil de l'eau.

## Licence

Au choix, sous l'une de ces deux licences (comme la plupart des projets Rust) :

- [MIT](LICENSE-MIT)
- [Apache 2.0](LICENSE-APACHE)

Sauf mention contraire, toute contribution proposée à ce projet est publiée sous ces deux mêmes licences, sans condition supplémentaire.
