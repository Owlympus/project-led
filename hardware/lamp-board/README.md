# Carte de la lampe : fiche de conception

Circuit imprimé de la lampe ([ADR-0019](../../.claude/decisions/0019-circuit-imprime-puce-sur-la-carte.md)), alimenté par un bloc 12 V externe ([ADR-0018](../../.claude/decisions/0018-alimentation-externe-12v.md)).

**Statut : version 0.3, prête à relire, pas encore à commander** (2026-12-26). Les 5 points de la relecture sont corrigés dans le schéma et le circuit. Les références des composants sont **validées**, mais le contour dépend encore du pied (voir *Avant la commande*).

## Vue d'ensemble

```
                 ┌──────── bornier bande : +12 V ───────────────────────────────┐
entrée 12 V► fusible ─► anti-inversion ─► +12V ─┬─ 1000 µF                    │
             réarmable   (MOSFET P)      + TVS  │                              ▼
                                                └─► abaisseur ─► +5V_BUCK ─┬─► 74AHCT1G125 ─► 330 Ω ─► DIN bande
                                                    12 V → 5 V             │        ▲
                                                                           │      GPIO2
                                       USB-C VBUS ─► diode ─┐              │
                                                            ├─► +5V_SYS ◄──┘ diode
                                                            ▼
                                                    régulateur 3,3 V ─► +3V3 ─► ESP32-C6-MINI-1
                                                                                 ├─ GPIO12/13 ◄─► USB-C D−/D+
                                                                                 ├─ GPIO3 ◄── bouton tactile
                                                                                 └─ EN / GPIO9 ◄── Reset / Boot
```

Points clés :
- **Toute la carte est en basse tension** (12 V au plus).
- **Le 5 V a deux sources possibles** : l'abaisseur (lampe branchée) et l'USB-C (débogage). Une diode sur chacune empêche le 5 V de l'abaisseur de remonter dans le Mac, et inversement. On peut donc brancher l'USB pendant que la lampe est alimentée : c'était interdit avec la carte de développement (`HARDWARE.md`, « trois alimentations mutuellement exclusives »).
- **L'adaptateur de niveau est alimenté par l'abaisseur seul** (avant la diode) : il a ses 5 V pleins, et il n'a de toute façon rien à faire sans le 12 V de la bande. Sur l'USB seul, la puce démarre mais la bande reste éteinte, ce qui est normal.

## Blocs et composants proposés

### 1. Entrée 12 V

| Rôle | Proposition | Notes |
|---|---|---|
| Prise | Jack **5,5 × 2,1 mm** centre positif, **vissé dans le pied**, relié par deux fils à un **bornier 2 points** sur la carte | Le pied encaisse les efforts du câble, et la prise se remplace sans toucher à la carte. Bloc externe fermé, 12 V 5 A |
| Fusible | **Fusible réarmable** (PTC) **5 A** de maintien, 30 V, format 2920 | Bande de 2 m : 30 W max → 2,5 A ; reste de la carte < 0,3 A, soit ~2,8 A. Le maintien baisse à chaud : 3,3 A à 60 °C |
| Anti-inversion | **MOSFET canal P** **AO4407A** (−30 V, −12 A, V<sub>GS</sub> max ±25 V), grille à la masse par une résistance, **Zener de 12 V** entre grille et source | Presque aucune perte (~0,1 W à 2,8 A), contrairement à une diode. La Zener limite la tension de grille pendant une surtension |
| Surtension | **Diode TVS** SMBJ15A (15 V de tension de veille) | Pointes à la connexion du bloc |
| Réserve de la bande | **1000 µF / 25 V**, électrolytique traversant | 16 V minimum ; 25 V pour la marge |

Pistes du +12 V et de la masse de la bande **larges** (≥ 1,5 mm en cuivre 35 µm pour ~2 A, à recalculer avec un calculateur de largeur de piste).

### 2. Abaisseur 12 V → 5 V

| Rôle | Proposition | Notes |
|---|---|---|
| Circuit | **AP63205** (Diodes Inc.), sortie **fixe 5 V**, 2 A, entrée 3,8 à 32 V, boîtier TSOT-23-6 | Sortie fixe : pas de pont de résistances, rien à régler |
| Entrée | 10 µF / 25 V céramique + 100 nF, au plus près | Fiche technique |
| Inductance | **4,7 µH** (la carte d'évaluation utilise aussi 6,8 µH) | Courant de saturation > 2 A ; à vérifier dans la dernière révision de la fiche |
| Sortie | **2 × 22 µF** céramique X5R / X7R (≥ 44 µF au total, recommandé) | Fiche technique |
| Amorçage (BST) | 100 nF entre BST et SW | Fiche technique |
| Activation (EN) | Reliée à l'entrée 12 V | Toujours en marche |

Besoin réel : ~0,5 A au plus (puce en émission Wi-Fi, ~0,35 A en pointe, plus le régulateur et l'adaptateur de niveau). 2 A laisse beaucoup de marge.

Sources : [fiche technique AP63200/01/03/05](https://cdn.sparkfun.com/assets/e/3/d/9/d/AP63200-AP63201-AP63203-AP63205.pdf), [guide de la carte d'évaluation AP63205](https://www.diodes.com/assets/Evaluation-Boards/AP63205-EVB-User-Guide.pdf).

### 3. Alimentation 5 V commune et 3,3 V

| Rôle | Proposition | Notes |
|---|---|---|
| Diodes du 5 V | 2 **diodes Schottky** ~1 A (ex. famille SS14) : abaisseur → +5V_SYS et VBUS → +5V_SYS | Chute ~0,3 à 0,4 V : +5V_SYS ≈ 4,6 V, suffisant pour le régulateur 3,3 V |
| Régulateur 3,3 V | **Régulateur linéaire 600 mA** à faible chute (ex. AP2112K-3.3) | Espressif recommande ≥ 500 mA pour la puce ; à vérifier |
| Condensateurs | 1 µF en entrée et en sortie du régulateur (fiche technique), plus 22 µF + 100 nF près du module | Schéma de référence du module |

### 4. Module ESP32-C6

| Rôle | Proposition | Notes |
|---|---|---|
| Module | **ESP32-C6-MINI-1** (antenne intégrée, 4 Mo de flash) | ~13 × 17 mm. Variante MINI-1U pour une antenne externe, si le boîtier l'exige |
| Antenne | Au **bord de la carte**, sans cuivre ni composant dessous ni autour (dimensions dans la fiche du module) | Pas de métal autour dans le boîtier non plus |
| EN (reset) | 10 kΩ vers +3V3, 1 µF vers la masse, **bouton Reset** vers la masse | Valeurs recommandées dans la fiche du module (section 9) |
| GPIO9 (Boot) | **Bouton Boot** vers la masse ; résistance de tirage de 10 kΩ vers +3V3 | Broche de démarrage : à l'état haut au démarrage pour lancer le programme |
| GPIO8 | Résistance de tirage de 10 kΩ vers +3V3 | Broche de démarrage : doit être haute pour le mode téléchargement (fiche du module, tableau 4-3) |
| GPIO4, 5, 15 | Laissées libres | Autres broches de démarrage |

Le flash et les logs passent par l'**USB natif** de la puce (USB Serial/JTAG) : pas de puce de conversion USB-série. `espflash` sait redémarrer la puce en mode téléchargement par l'USB ; les boutons ne servent qu'en secours.

Sources : [fiche du module ESP32-C6-MINI-1](https://documentation.espressif.com/esp32-c6-mini-1_mini-1u_datasheet_en.pdf), [liste de contrôle de schéma d'Espressif](https://docs.espressif.com/projects/esp-hardware-design-guidelines/en/latest/esp32c6/schematic-checklist.html), [schéma de la DevKitM-1](https://dl.espressif.com/dl/schematics/esp32-c6-devkitm-1-schematics.pdf).

### 5. USB-C (débogage)

| Rôle | Proposition | Notes |
|---|---|---|
| Prise | USB-C femelle 16 broches, montage en surface | Posée par le fabricant |
| CC1, CC2 | **5,1 kΩ** chacune vers la masse | Pour que le Mac fournisse le 5 V |
| D+ / D− | GPIO13 (D+) et GPIO12 (D−), en reliant les deux rangées de la prise ; 22 Ω en série sur chacune | La prise USB-C est réversible ; résistances prévues par Espressif |
| Protection | Protection contre les décharges électrostatiques sur D+ / D− et VBUS (ex. USBLC6-2SC6) | La prise est à l'extérieur de la lampe |

### 6. Bande

| Rôle | Proposition | Notes |
|---|---|---|
| Adaptateur de niveau | **74AHCT1G125** (une seule porte, SOT-23-5), alimenté par +5V_BUCK, 100 nF au plus près ; OE à la masse | Remplace le 74AHCT125 à quatre portes |
| Résistance série | 330 Ω entre la sortie et DIN | Comme sur la plaque d'essai |
| Tirage de GPIO2 | 100 kΩ vers la masse | La ligne de la bande ne flotte pas pendant le démarrage |
| Connecteur | **Bornier 4 points** (ou connecteur JST), dans l'ordre de la bande : +12 V, DIN, BIN, GND | BIN relié à la masse sur la carte (comme aujourd'hui). Le câble de la bande se termine en JST SM : prévoir l'adaptation |

### 7. Bouton tactile

| Rôle | Proposition | Notes |
|---|---|---|
| Connecteur | 3 points : +3V3, sortie → GPIO3, GND | Pour le module TTP223 actuel, placé là où on touche la lampe. Le firmware garde son tirage interne vers la masse |

### Pas sur la carte (pour l'instant)

- **LED d'état de la carte** (WS2812 sur GPIO8) : inutile dans un tube, la bande affiche déjà les signaux d'état. Le firmware peut continuer à l'envoyer sans rien de branché. À rediscuter.
- **Trous de fixation** : dépendent du boîtier (étape 5).

## Liaisons (« netlist »)

| Signal | Relie |
|---|---|
| `VIN_RAW` | Prise jack (+) → bornier J1 → fusible |
| `VIN_FUSED` | Fusible → MOSFET anti-inversion |
| `Q1_GATE` | Grille du MOSFET → 10 kΩ vers GND, Zener 12 V vers `+12V` |
| `+12V` | MOSFET → TVS, 1000 µF, entrée AP63205 (VIN, EN), bornier bande +12 V |
| `SW` | AP63205 SW → inductance, condensateur d'amorçage |
| `+5V_BUCK` | Inductance → 2 × 22 µF, FB de l'AP63205, VCC du 74AHCT1G125, diode Schottky → `+5V_SYS` |
| `VBUS` | USB-C VBUS → protection, diode Schottky → `+5V_SYS` |
| `+5V_SYS` | Les deux diodes → entrée du régulateur 3,3 V |
| `+3V3` | Sortie du régulateur → module 3V3, tirages de EN, GPIO8, GPIO9, connecteur du bouton |
| `EN` | Module EN → 10 kΩ, 1 µF, bouton Reset |
| `GPIO9` | Module → bouton Boot, tirage |
| `GPIO2` (`STRIP_DATA_3V3`) | Module → entrée A du 74AHCT1G125, 100 kΩ vers GND |
| `STRIP_DIN` | Sortie Y du 74AHCT1G125 → 330 Ω → bornier DIN |
| `GPIO3` | Module → connecteur du bouton tactile |
| `USB_DP_MCU` / `USB_DN_MCU` | Module GPIO13 / GPIO12 → 22 Ω |
| `USB_DP` / `USB_DN` | 22 Ω → protection → USB-C D+ / D− |
| `CC1` / `CC2` | USB-C → 5,1 kΩ → GND |
| `GND` | Commune : bornier J1 (−), bande GND et BIN, USB-C, tout le reste ; plan de masse sur une face |

## Schéma (version 0.3, 2026-12-26)

- `lamp-board.kicad_pro` / `lamp-board.kicad_sch` : le projet KiCad (KiCad 10), sur une page A3 en 7 blocs numérotés comme cette fiche.
- `lamp-board.pdf` : le même schéma en PDF, pour le relire sans KiCad (ou sur GitHub). À réexporter après chaque changement :

  ```bash
  kicad-cli sch export pdf -o lamp-board.pdf lamp-board.kicad_sch
  ```

- Chaque broche est reliée à son signal par une **étiquette** (le nom du signal) au bout d'un petit fil : deux étiquettes du même nom sont reliées, comme si un fil les joignait. Les broches inutilisées du module portent une croix (« non connectée »).
- Les symboles et empreintes viennent des **bibliothèques officielles de KiCad 10** (le module est dans `RF_Module`) ; ils sont copiés dans le fichier du schéma, qui s'ouvre donc même sans elles.
- Les cinq symboles `PWR_FLAG` ne sont pas des composants : ils disent au contrôle électrique que ces alimentations sont bien fournies (par un connecteur, un MOSFET ou une diode, que KiCad ne reconnaît pas comme des sources).

**Contrôle électrique (ERC) : 0 erreur, 0 avertissement.** Pour le relancer :

```bash
kicad-cli sch erc --severity-all lamp-board.kicad_sch
```

La liste des liaisons exportée par KiCad (`kicad-cli sch export netlist`) a aussi été relue après les modifications : 24 signaux, conformes à la section *Liaisons* ci-dessus.

### Références

**Validées par le propriétaire (2026-12-26).** Seul C9 a changé depuis : 22 µF au lieu de 10, pour suivre le schéma de référence du module.

Les codes `C…` sont ceux de LCSC / JLCPCB ; stock vu le 2026-12-26, à revérifier au moment de commander.

| Repère | Valeur / référence | Empreinte | Point à vérifier |
|---|---|---|---|
| J1 | **Phoenix MKDS 1,5/2-5,08** (1715721, `C480516`), bornier à vis 2 points (`+12V`, `GND`) | Phoenix MKDS 1,5 | 17,5 A ; fil souple jusqu'à 1,5 mm² ; serrage 0,5 à 0,6 Nm |
| hors carte | **Tensility [54-00151](https://www.digikey.com/en/products/detail/tensility-international-corp/54-00151/9829987)** : prise jack 5,5 × 2,1 mm à visser, 7,5 A / 48 V, filetage M11 × 1, corps en nylon, bornes à souder | montée dans le pied | Valeurs lues chez les distributeurs. Diamètre du trou et épaisseur de paroi maximale : à prendre sur le plan du fabricant avant de dessiner le pied |
| F1 | **LUTE 2920L500/30GR** (`C19078763`), 5 A de maintien, 30 V | 2920 | 3,77 A à 50 °C, 3,32 A à 60 °C. Déclenche à 10 A : avec un bloc de 5 A, c'est surtout la protection du bloc qui agira |
| Q1 | **AO4407A** (`C16072`), MOSFET P −30 V, V<sub>GS</sub> ±25 V | SOIC-8 | Brochage conforme à la fiche |
| D4 | **BZT52C12** (`C173429`), Zener 12 V | SOD-123 | |
| R1 | 10 kΩ (grille de Q1 vers la masse), `C25804` | 0603 | |
| D1 | **SMBJ15CA** (TVS bidirectionnelle), Littelfuse `C78809` | SMB | |
| C1 | **Nippon Chemi-Con EKYA250ETD102MJ20S** (`C3008478`), 1000 µF / 25 V, 105 °C | radial 10 mm, pas de 5 mm | **Jusqu'à 21,5 mm de haut** : à prévoir dans le pied. Stock faible (895) |
| J3 | **Phoenix MKDS 1,5/4-5,08** (1715747, `C5443561`), bornier à vis 4 points | Phoenix MKDS 1,5 | Comme J1 ; adaptation au JST SM de la bande |
| U1 | **AP63205WU-7**, Diodes Inc. `C2071056` | TSOT-23-6 | Brochage conforme à la fiche |
| L1 | **cjiang FNR5040S4R7MT** (`C167963`), 4,7 µH | 5 × 5 mm (FNR5040S) | Saturation 3,5 A, échauffement 3 A, 39 mΩ au plus ; l'empreinte est faite pour elle |
| C2 / C3 / C4 | 10 µF 25 V `C9807` / 100 nF 50 V `C14663` (C3 et C4) | 1206 / 0603 / 0603 | |
| C5, C6 | 22 µF 25 V, `C12891` | 1206 | 25 V au lieu de 16 V : la céramique perd moins de capacité |
| D2, D3 | **SS14** (Schottky 1 A, 40 V), MDD `C2480` | SMA | Polarité conforme à la fiche |
| U2 | **AP2112K-3.3TRG1**, Diodes Inc. `C51118` | SOT-23-5 | Brochage conforme à la fiche ; 600 mA au minimum |
| C7, C8 | 1 µF 50 V, `C15849` | 0603 | |
| U3 | **ESP32-C6-MINI-1-N4** (4 Mo), `C5736265` | `RF_Module:ESP32-C6-MINI-1` | 15 mm libres autour de l'antenne |
| C9, C10, C11 | 22 µF 25 V `C45783`, 100 nF 50 V `C14663`, 1 µF 50 V `C15849` | 0805, 0603, 0603 | Valeurs du schéma de référence du module (C9 corrigé : c'était 10 µF) |
| R2, R3, R4 | 10 kΩ (EN, GPIO9, GPIO8), `C25804` | 0603 | Conformes à la fiche du module |
| SW1, SW2 | **C&K KMR221NGLFS** (`C269272`), boutons Reset et Boot | CK KMR2 | De secours : dans le pied, pas besoin d'y accéder. Version **NG** (sans broche de masse), car l'empreinte n'a pas cette pastille |
| J2 | **HCTL HC-TYPE-C-16P-01A** (`C2894897`), prise USB-C 16 broches | HCTL HC-TYPE-C-16P-01A | Posée par le fabricant |
| R5, R6 | 5,1 kΩ (CC1, CC2), `C23186` | 0603 | |
| U4 | **USBLC6-2SC6**, STMicroelectronics `C7519` | SOT-23-6 | Brochage conforme à la fiche |
| U5 | **SN74AHCT1G125DBVR**, Texas Instruments `C7484` | SOT-23-5 | Brochage conforme à la fiche |
| C12 | 100 nF 50 V, `C14663` | 0603 | |
| R7 | 330 Ω, `C23138` | 0603 | |
| R8 | 100 kΩ (GPIO2 vers la masse), `C25803` | 0603 | |
| R9, R10 | 22 Ω (D−, D+), `C23345` | 0603 | |
| J4 | **JST B3B-PH-K-S** (`C131339`), connecteur 3 points pour le TTP223 | JST PH 2 mm | Vertical ; prévoir un câble JST PH 3 points |

## Circuit imprimé (version 0.3, 2026-12-26)

![Vue de dessus de la carte routée](lamp-board-top.png)

![Vue de dessous (plan de masse)](lamp-board-bottom.png)

`lamp-board.kicad_pcb` contient les 40 empreintes, reliées au schéma, placées par bloc :

- **Contour provisoire de 74,6 × 30 mm** (l'antenne dépasse d'environ 5,4 mm en plus) : la carte ira dans le pied de la lampe ([ADR-0020](../../.claude/decisions/0020-carte-dans-le-pied.md)), dont les cotes ne sont pas encore fixées.
- **Bord gauche = arrière de la lampe** : bornier d'entrée 12 V (J1, `+12V` en haut et `GND` en bas, écrits sur la carte) et prise USB-C (J2), qui doit rester accessible depuis l'arrière du pied.
- **Bord droit** : le module, dont l'antenne **dépasse de la carte**, comme le recommande Espressif. Garder 15 mm libres autour dans le pied, bande et acier compris.
- **Bord du bas** : le bornier de la bande (J3), entrée des fils vers l'extérieur. De gauche à droite, vu de dessus avec les prises à gauche : **+12V, DIN, BIN, GND**, écrits sur la carte.
- Entre les deux : protection d'entrée et 1000 µF à gauche, abaisseur au milieu, 5 V / 3,3 V puis découplage et boutons autour du module, adaptateur de niveau près du bornier.
- **Plan de masse** (GND) sur toute la face arrière, et remplissage de masse sur la face avant autour des pistes.

**Classes de pistes** (dans le projet, *Fichier → Configuration de la carte → Classes d'équipotentielles*) :

| Classe | Signaux | Largeur | Isolement |
|---|---|---|---|
| `Power_12V` | `VIN_RAW`, `VIN_FUSED`, `+12V` | 1,5 mm | 0,3 mm |
| `Power` | `GND`, `SW`, `+5V_BUCK`, `+5V_SYS`, `VBUS`, `+3V3` | 0,6 mm | 0,2 mm |
| `Default` | le reste | 0,25 mm | 0,15 mm |

Règles minimales réglées pour un fabricant courant à deux couches (pistes et isolements ≥ 0,15 mm, vias ≥ 0,5 mm / perçage 0,3 mm, 0,3 mm du bord), un peu au-dessus des limites de JLCPCB.

**Routage**, refait par Claude avec un petit routeur automatique écrit pour l'occasion, puis relu sur l'image du cuivre : 243 segments de piste, 159 vias.

- **12 V** : larges plages de cuivre du bornier d'entrée jusqu'à celui de la bande, pas seulement des pistes.
- **Abaisseur** : C3 puis C2 juste sous U1, sur la face avant, avec leurs vias de masse à côté ; plages de cuivre pour `SW` et `+5V_BUCK`.
- **Module** : 4 vias de masse sous son plot central ; C10 (100 nF) au plus près de la broche 3V3, puis C9.
- **Face arrière** : presque entièrement de la masse, avec seulement quelques courts passages.
- **Isolement de la classe `Default` : 0,15 mm**, nécessaire pour sortir de la prise USB-C (pastilles au pas de 0,5 mm) ; au-dessus du minimum de JLCPCB (0,1 mm).
- Règle de `lamp-board.kicad_dru` : une seule branche de raccord thermique suffit pour les pastilles de masse sur le remplissage avant (elles sont déjà reliées par piste et via).

**Contrôle des règles (DRC), avec comparaison au schéma :**
- **0 différence** avec le schéma, **0 connexion manquante**, 0 erreur de piste ;
- restent 2 erreurs dans l'empreinte de la prise USB-C elle-même (0,185 mm entre une pastille de masse et un trou de fixation, pour 0,2 mm demandés) : à montrer au fabricant ;
- 9 avertissements de sérigraphie (7 contours coupés par le bord, là où les prises et borniers dépassent, et 2 traits sur du cuivre nu) : sans conséquence.

**À savoir :**
- quelques pistes passent sous le module, hors zone d'antenne : admis en général, à confirmer avec le guide d'Espressif ;
- D+ et D− font environ 60 et 70 mm, sans être tracés en paire serrée : suffisant en USB pleine vitesse (12 Mbit/s).

**Attention :** KiCad réenregistre le projet (`.kicad_pro`) en se fermant. Ne pas modifier ces fichiers hors de KiCad pendant qu'il les a ouverts (fichiers `~*.lck` présents), sinon ses réglages en mémoire écrasent les modifications.

```bash
kicad-cli pcb drc --schematic-parity lamp-board.kicad_pcb
```

### Conseils de routage (pour retoucher à la main)

- Commencer par l'**abaisseur** : boucle d'entrée (C2, C3, U1) et nœud `SW` (U1 → L1, C4) **les plus courts possible**, condensateurs de sortie juste après L1. C'est la partie la plus sensible de la carte.
- Le **12 V de la bande** (J1 → F1 → Q1 → C1 → J3) en pistes larges (classe `Power_12V`), et retour par le plan de masse.
- **USB** : D+ et D− côte à côte, de même longueur à peu près, sans via si possible. En USB pleine vitesse (12 Mbit/s), la longueur (~60 mm) n'est pas un problème.
- Découplage du module (C9, C10) au plus près de sa broche 3V3.
- Ni piste ni cuivre dans la zone de l'antenne.
- Après le routage : remplir les zones (touche B), relancer le DRC.

## Relecture du circuit (2026-12-26)

La première version du circuit avait 5 défauts, tous corrigés dans la version 0.2 (la 0.3 remplace seulement la prise jack soudée par un bornier) :

| # | Défaut | Correction |
|---|---|---|
| 1 | Bornier J3 monté à l'envers (fils vers l'intérieur) | Tourné de 180° ; ordre des fils écrit sur la carte |
| 2 | Fusible trop faible pour 2 m de bande (~2,8 A) | 5 A de maintien, 3,3 A à 60 °C |
| 3 | Condensateurs d'entrée de l'abaisseur trop loin de U1 | C2 et C3 collés à U1, vias de masse à côté |
| 4 | Carte présente sous l'antenne | Carte raccourcie, l'antenne dépasse |
| 5 | Grille de Q1 sans protection contre les surtensions | Zener de 12 V (D4) |

Ajoutés aussi : MOSFET prévu pour ce courant, 100 kΩ sur GPIO2, 22 Ω sur D+ et D−, vias de masse sous le module, C9 et C10 rapprochés.

**Brochages** de l'AP2112K, du 74AHCT1G125, de l'USBLC6-2SC6 et de la SS14 comparés à leurs fiches (2026-12-26) : tous conformes. Des copies circulent sous les mêmes noms : commander avec les codes indiqués plus haut.

### Avant la commande

- **Rien n'a été essayé en vrai** : commander d'abord le minimum d'exemplaires.
- **Contour et trous de fixation** : dépendent du pied. Si le contour change beaucoup, une partie du routage sera à reprendre.
- **Références** : une par pièce, dans le tableau plus haut ; stock à revérifier.
- **Soudure à la main** à prévoir pour les pièces traversantes (J1, J3, J4, C1), si le fabricant ne les pose pas.
- **Firmware** : le module a 4 Mo de flash (8 Mo sur la carte de développement). Le programme y tient (2,08 Mo, 50 % de la place), mais les mises à jour par Wi-Fi (ADR-0021) demandent deux exemplaires, donc 8 Mo. Proposition à valider avant la commande : variante **ESP32-C6-MINI-1-H8**, mêmes dimensions.

**Vue 3D** (⌥ + 3 sur Mac, ou *Affichage → Visualiseur 3D*) : KiCad 10.0.9 ne fournit pas les modèles 3D du module (U3), de la prise USB-C (J2) et du fusible (F1). Leurs empreintes sont bien sur la carte : sans effet sur la fabrication.
- **Module** : relié au modèle 3D de la [bibliothèque d'Espressif](https://github.com/espressif/kicad-libraries), à installer pour le voir (gestionnaire de plugins et de contenu de KiCad). Sans elle, la carte s'ouvre normalement, module invisible.
- **Ne pas remplacer l'empreinte** du module par celle d'Espressif : son origine est décalée de 2,7 mm, les pistes ne tomberaient plus sur les pastilles. Le décalage du modèle 3D en tient compte.
- **Prise USB-C** : relié au modèle exact (HCTL, LCSC `C2894897`), à récupérer avec [easyeda2kicad](https://github.com/uPesy/easyeda2kicad.py) dans son dossier par défaut (`~/Documents/KiCad/easyeda2kicad`). Il n'est pas dans le dépôt, qui est public : droit de le republier non vérifié. Sans lui, la prise est seulement invisible en 3D.

  ```bash
  brew install easyeda2kicad
  ```

  ```bash
  easyeda2kicad --3d --lcsc_id=C2894897
  ```

- **Fusible** : modèle provisoire, un 1210 agrandi à la taille d'un 2920, hauteur approximative.

## À faire

- [ ] Relire cette fiche et le schéma (propriétaire)
- [x] Installer KiCad (2026-12-07) ; ses bibliothèques officielles suffisent, celle d'Espressif ne sert qu'à voir le module en 3D
- [x] Choisir une référence exacte et disponible pour chaque pièce (2026-12-26)
- [x] Valider ces dernières références (propriétaire, 2026-12-26)
- [x] Confirmer les tirages de EN, GPIO8 et GPIO9 avec le schéma de référence du module ; C9 passé à 22 µF (2026-12-26)
- [x] Écrire le schéma (`lamp-board.kicad_sch`), passer le contrôle électrique (ERC) : 0 erreur (2026-12-07)
- [x] Préparer le circuit imprimé : empreintes, contour provisoire, placement par bloc, plan de masse, classes de pistes (2026-12-07)
- [x] Routage, contrôle des règles de fabrication (DRC) : 0 connexion manquante, 0 erreur de piste (2026-12-08)
- [x] Relire le circuit : liaisons, fiches techniques, routage (2026-12-26)
- [x] Régler les 5 points de la relecture et ajouter les améliorations conseillées ; ERC et DRC relancés (2026-12-26)
- [x] Ranger la sérigraphie (2026-12-26)
- [x] Valider la prise jack, le fusible, le MOSFET et la Zener (propriétaire, 2026-12-26)
- [x] Comparer les quatre derniers brochages à leurs fiches (2026-12-26)
- [ ] Taille de la carte selon le boîtier (le routage sera alors à reprendre)
- [ ] Module : confirmer la variante 8 Mo (H8), son prix, son stock et sa pose par le fabricant
- [x] Firmware : 2,08 Mo sur les 4,13 Mo disponibles avec 4 Mo de flash, table des partitions par défaut (2026-12-26)
