# Carte de la lampe : fiche de conception

Circuit imprimé de la lampe ([ADR-0019](../../.claude/decisions/0019-circuit-imprime-puce-sur-la-carte.md)), alimenté par un bloc 12 V externe ([ADR-0018](../../.claude/decisions/0018-alimentation-externe-12v.md)).

**Statut : proposition, pas prête à commander** (voir *Relecture du circuit*). Premier jet du schéma dans `lamp-board.kicad_sch` (section *Schéma*). Les références de composants ne sont pas encore décidées ; chaque valeur marquée « à vérifier » doit être contrôlée dans la fiche technique avant le schéma KiCad.

## Vue d'ensemble

```
                 ┌──────── bornier bande : +12 V ───────────────────────────────┐
jack 12 V ─► fusible ─► anti-inversion ─► +12V ─┬─ 1000 µF                    │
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
| Prise | Jack **5,5 × 2,1 mm**, traversant, centre positif | Standard des blocs 12 V (ADR-0018, à confirmer) |
| Fusible | **Fusible réarmable** (PTC), ~2,5 à 3 A de courant de maintien, ≥ 16 V | Bande de 2 m : 30 W max → 2,5 A ; reste de la carte < 0,3 A. Valeur à relever, voir *Relecture du circuit* |
| Anti-inversion | **MOSFET canal P** (≥ 20 V, ≥ 5 A, V<sub>GS</sub> max ±20 V, ex. famille AO4407), grille à la masse par une résistance | Presque aucune perte, contrairement à une diode (~0,8 W perdus à 2 A). V<sub>GS</sub> ±20 V : à 12 V, un MOSFET limité à ±12 V serait à sa limite |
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
| Condensateurs | 1 µF en entrée et en sortie du régulateur (fiche technique), plus 10 µF + 100 nF près du module | |

### 4. Module ESP32-C6

| Rôle | Proposition | Notes |
|---|---|---|
| Module | **ESP32-C6-MINI-1** (antenne intégrée, 4 Mo de flash) | ~13 × 17 mm. Variante MINI-1U pour une antenne externe, si le boîtier l'exige |
| Antenne | Au **bord de la carte**, sans cuivre ni composant dessous ni autour (dimensions dans la fiche du module) | Pas de métal autour dans le boîtier non plus |
| EN (reset) | 10 kΩ vers +3V3, 1 µF vers la masse, **bouton Reset** vers la masse | Valeurs des recommandations d'Espressif, à vérifier avec le schéma de référence du module |
| GPIO9 (Boot) | **Bouton Boot** vers la masse ; résistance de tirage vers +3V3 | Broche de démarrage : à l'état haut au démarrage pour lancer le programme |
| GPIO8 | Résistance de tirage vers +3V3 | Broche de démarrage : doit être haute pour le mode téléchargement. À vérifier dans le tableau des broches de démarrage de la fiche du module |
| GPIO4, 5, 15 | Laissées libres | Autres broches de démarrage |

Le flash et les logs passent par l'**USB natif** de la puce (USB Serial/JTAG) : pas de puce de conversion USB-série. `espflash` sait redémarrer la puce en mode téléchargement par l'USB ; les boutons ne servent qu'en secours.

Sources : [fiche du module ESP32-C6-MINI-1](https://documentation.espressif.com/esp32-c6-mini-1_mini-1u_datasheet_en.pdf), [liste de contrôle de schéma d'Espressif](https://docs.espressif.com/projects/esp-hardware-design-guidelines/en/latest/esp32c6/schematic-checklist.html), [schéma de la DevKitM-1](https://dl.espressif.com/dl/schematics/esp32-c6-devkitm-1-schematics.pdf).

### 5. USB-C (débogage)

| Rôle | Proposition | Notes |
|---|---|---|
| Prise | USB-C femelle 16 broches, montage en surface | Posée par le fabricant |
| CC1, CC2 | **5,1 kΩ** chacune vers la masse | Pour que le Mac fournisse le 5 V |
| D+ / D− | GPIO13 (D+) et GPIO12 (D−), en reliant les deux rangées de la prise | La prise USB-C est réversible |
| Protection | Protection contre les décharges électrostatiques sur D+ / D− et VBUS (ex. USBLC6-2SC6) | La prise est à l'extérieur de la lampe |

### 6. Bande

| Rôle | Proposition | Notes |
|---|---|---|
| Adaptateur de niveau | **74AHCT1G125** (une seule porte, SOT-23-5), alimenté par +5V_BUCK, 100 nF au plus près ; OE à la masse | Remplace le 74AHCT125 à quatre portes |
| Résistance série | 330 Ω entre la sortie et DIN | Comme sur la plaque d'essai |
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
| `VIN_RAW` | Jack (+) → fusible |
| `VIN_FUSED` | Fusible → MOSFET anti-inversion |
| `+12V` | MOSFET → TVS, 1000 µF, entrée AP63205 (VIN, EN), bornier bande +12 V |
| `SW` | AP63205 SW → inductance, condensateur d'amorçage |
| `+5V_BUCK` | Inductance → 2 × 22 µF, FB de l'AP63205, VCC du 74AHCT1G125, diode Schottky → `+5V_SYS` |
| `VBUS` | USB-C VBUS → protection, diode Schottky → `+5V_SYS` |
| `+5V_SYS` | Les deux diodes → entrée du régulateur 3,3 V |
| `+3V3` | Sortie du régulateur → module 3V3, tirages de EN, GPIO8, GPIO9, connecteur du bouton |
| `EN` | Module EN → 10 kΩ, 1 µF, bouton Reset |
| `GPIO9` | Module → bouton Boot, tirage |
| `GPIO2` | Module → entrée A du 74AHCT1G125 |
| `STRIP_DIN` | Sortie Y du 74AHCT1G125 → 330 Ω → bornier DIN |
| `GPIO3` | Module → connecteur du bouton tactile |
| `USB_DP` / `USB_DN` | Module GPIO13 / GPIO12 → protection → USB-C D+ / D− |
| `CC1` / `CC2` | USB-C → 5,1 kΩ → GND |
| `GND` | Commune : jack (−), bande GND et BIN, USB-C, tout le reste ; plan de masse sur une face |

## Schéma (première version, 2026-12-07)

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

La liste des liaisons exportée par KiCad (`kicad-cli sch export netlist`) a aussi été comparée signal par signal à la section *Liaisons* ci-dessus : 22 signaux, identiques.

### Références retenues pour ce premier jet

Toutes **à vérifier** (fiche technique, puis disponibilité chez le fabricant de cartes) avant la commande :

| Repère | Valeur / référence | Empreinte | Point à vérifier |
|---|---|---|---|
| J1 | Jack 5,5 × 2,1 mm | `BarrelJack_Horizontal` (générique) | Empreinte de la prise réellement choisie ; **quelle broche est le centre (+)** |
| F1 | Fusible réarmable, 2,5 A de maintien, 16 V | 1812 | Référence exacte, courant de déclenchement |
| Q1 | **AO3407A** (MOSFET P, SOT-23, −30 V, V<sub>GS</sub> ±20 V) | SOT-23 | Courant et résistance à 2 A ; brochage G-S-D |
| R1 | 10 kΩ (grille de Q1 vers la masse) | 0603 | |
| D1 | **SMBJ15CA** (TVS bidirectionnelle) | SMB | |
| C1 | 1000 µF / 25 V | radial 10 mm, pas de 5 mm | Hauteur dans le boîtier |
| J3 | Bornier 4 points, pas de 5,08 mm | Phoenix MKDS 1,5 | Ou un connecteur JST ; adaptation au JST SM de la bande |
| U1 | **AP63205WU** | TSOT-23-6 | Valeurs de la dernière révision de la fiche |
| L1 | 4,7 µH, 3 A | 5 × 5 mm (FNR5040S) | Courant de saturation, résistance |
| C2 / C3 / C4 | 10 µF 25 V / 100 nF 50 V / 100 nF | 1206 / 0603 / 0603 | |
| C5, C6 | 22 µF 16 V | 1206 | |
| D2, D3 | **SS14** (Schottky 1 A, 40 V) | SMA | |
| U2 | **AP2112K-3.3** | SOT-23-5 | Courant en pointe du module |
| C7, C8 | 1 µF | 0603 | |
| U3 | **ESP32-C6-MINI-1** (4 Mo) | `RF_Module:ESP32-C6-MINI-1` | Zone sans cuivre de l'antenne |
| C9, C10, C11 | 10 µF, 100 nF, 1 µF | 0805, 0603, 0603 | Valeurs du schéma de référence du module |
| R2, R3, R4 | 10 kΩ (EN, GPIO9, GPIO8) | 0603 | Tirage de GPIO8 et GPIO9 : tableau des broches de démarrage |
| SW1, SW2 | Boutons Reset, Boot | CK KMR2 | Accessibilité dans le boîtier |
| J2 | Prise USB-C 16 broches | HCTL HC-TYPE-C-16P-01A | Disponible et posée par le fabricant |
| R5, R6 | 5,1 kΩ (CC1, CC2) | 0603 | |
| U4 | **USBLC6-2SC6** | SOT-23-6 | |
| U5 | **74AHCT1G125** | SOT-23-5 | |
| C12 | 100 nF | 0603 | |
| R7 | 330 Ω | 0603 | |
| J4 | Connecteur 3 points pour le TTP223 | JST PH 2 mm | |

## Circuit imprimé (routé, 2026-12-08)

![Vue de dessus de la carte routée](lamp-board-top.png)

![Vue de dessous (plan de masse)](lamp-board-bottom.png)

`lamp-board.kicad_pcb` contient les 36 empreintes, reliées au schéma (« Mettre à jour le PCB depuis le schéma », F8, les retrouvera), placées par bloc :

- **Contour provisoire de 80 × 30 mm** : la carte ira dans le pied de la lampe ([ADR-0020](../../.claude/decisions/0020-carte-dans-le-pied.md)) ; contour à reprendre quand les cotes du pied seront fixées.
- **Bord gauche = arrière de la lampe** : prise jack (J1) et prise USB-C (J2), tournées vers l'extérieur.
- **Bord droit** : le module, antenne au ras du bord. La zone interdite de l'antenne (dessinée dans l'empreinte) déborde de la carte et rien n'est placé dedans, mais la carte reste sous l'antenne : à corriger (relecture, point 4).
- **Bord du bas** : le bornier de la bande (J3), câbles prévus vers l'extérieur ; il est monté à l'envers, à corriger (relecture, point 1).
- Entre les deux : protection d'entrée et 1000 µF à gauche, abaisseur au milieu, 5 V / 3,3 V puis découplage et boutons autour du module, adaptateur de niveau près du bornier.
- **Plan de masse** (GND) sur toute la face arrière, et remplissage de masse sur la face avant autour des pistes (sauf sous l'antenne).

**Classes de pistes** (dans le projet, *Fichier → Configuration de la carte → Classes d'équipotentielles*) :

| Classe | Signaux | Largeur | Isolement |
|---|---|---|---|
| `Power_12V` | `VIN_RAW`, `VIN_FUSED`, `+12V` | 1,5 mm | 0,3 mm |
| `Power` | `GND`, `SW`, `+5V_BUCK`, `+5V_SYS`, `VBUS`, `+3V3` | 0,6 mm | 0,2 mm |
| `Default` | le reste | 0,25 mm | 0,15 mm |

Règles minimales réglées pour un fabricant courant à deux couches (pistes et isolements ≥ 0,15 mm, vias ≥ 0,5 mm / perçage 0,3 mm, 0,3 mm du bord), un peu au-dessus des limites de JLCPCB.

**Routage (2026-12-08)**, fait par Claude avec un petit routeur automatique écrit pour l'occasion (grille de 0,05 mm, deux couches, KiCad pour lire la carte et y écrire les pistes) : 245 segments de piste, 66 vias.

- Ordre : 12 V, abaisseur (`SW`, `BST`, `+5V_BUCK`), USB, alimentations 5 V et 3,3 V, puis les signaux ; la masse en dernier, chaque pastille de masse rejoignant le plan du dos par un via tout proche (25 vias de masse).
- La face avant porte presque tout ; la face arrière (le plan de masse) n'a que de courts passages, pour ne pas le découper.
- Largeurs des classes tenues, sauf là où la pastille est trop étroite : le 12 V passe en 0,6 mm sur les derniers 0,2 mm vers U1 ; une partie de `VBUS` en 0,4 mm ; les signaux de la prise USB-C (`CC1`, `CC2`, D+ et D−) en 0,2 mm à la sortie de la prise.
- **Isolement de la classe `Default` passé de 0,2 à 0,15 mm** : les pastilles de la prise USB-C sont au pas de 0,5 mm (0,2 mm entre elles), on ne pouvait pas en sortir avec 0,2 mm. 0,15 mm reste au-dessus du minimum de JLCPCB (0,1 mm).
- Règle ajoutée dans `lamp-board.kicad_dru` : une seule branche de raccord thermique suffit pour les pastilles de masse sur le remplissage avant (elles sont déjà reliées par piste et via).

**Contrôle des règles (DRC), avec comparaison au schéma :**
- parité avec le schéma : **0 différence** ;
- **0 connexion manquante**, 0 erreur de piste ;
- restent les 2 erreurs dans l'empreinte de la prise USB-C elle-même (0,185 mm entre deux pastilles de masse et un trou de fixation, pour 0,2 mm demandés) : à revoir avec l'empreinte de la prise réellement choisie ;
- des avertissements de sérigraphie (textes qui se chevauchent ou coupés par le bord, là où les prises dépassent) : sans conséquence, à ranger avant la commande.

**À relire à l'œil avant de commander** (un routeur automatique respecte les règles, pas toujours le bon sens) :
- la boucle de l'abaisseur (C2, C3, U1, L1, C5, C6) et ses vias de masse ;
- quelques pistes passent sous le module (face avant, sous son corps, hors zone d'antenne) : admis en général, à confirmer avec le guide de conception d'Espressif ;
- D+ et D− font environ 60 mm chacun, sans être tracés en paire serrée : suffisant en USB pleine vitesse (12 Mbit/s).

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

**Verdict : liaisons justes, mais carte pas prête à commander.** Relecture faite par Claude à partir des fichiers KiCad et des fiches techniques. Rien n'est encore modifié dans le schéma ni dans le circuit ; les corrections ci-dessous sont des **propositions**.

Vérifié :
- schéma et circuit comparés pastille par pastille : 171 pastilles, 0 écart ;
- brochages de l'AP63205 et de l'ESP32-C6-MINI-1 conformes à leurs fiches ; valeurs autour de l'AP63205 (4,7 µH, 10 µF, 2 × 22 µF, 100 nF) et de EN (10 kΩ, 1 µF) aussi ;
- GPIO2 (bande) et GPIO3 (bouton) conformes au firmware ;
- ERC et DRC relancés avec KiCad 10.0.9 (2026-12-26). ERC : 0 erreur, 0 avertissement. DRC : 0 connexion manquante, 0 différence avec le schéma ; restent les 2 erreurs connues de l'empreinte USB-C et 28 avertissements de sérigraphie.

### À régler avant la commande

| # | Point | Constat | Correction proposée |
|---|---|---|---|
| 1 | **Sens du bornier J3** | L'entrée des fils est tournée vers l'intérieur de la carte. **Confirmé** dans la vue 3D de KiCad (2026-12-26) | Tourner J3 de 180°, ce qui inverse l'ordre des fils, et refaire ses pistes |
| 2 | **Fusible F1 trop faible** | Pour une lampe de 2 m (ADR-0020) : jusqu'à ~2,8 A consommés, au-dessus des 2,5 A de maintien à 20 °C, valeur qui baisse encore avec la chaleur. En 1812, seuls des modèles de 2,6 A limités à [8 V](https://www.digikey.com/en/products/detail/littelfuse-inc/1812L260THDR/2091009) ou [12 V](https://www.lcsc.com/product-detail/C519813.html) ont été trouvés | Fusible d'au moins ~4 A de maintien à 20 °C, ≥ 16 V, dans un format plus grand ; référence à chercher, tenue à chaud à vérifier dans la fiche |
| 3 | **Condensateurs d'entrée de l'abaisseur (C2, C3)** | À 4 ou 5 mm de U1 ; le 12 V passe par la face arrière entre eux et U1, et le via de masse le plus proche de C3 est à 3,4 mm. La [fiche de l'AP63205](https://www.diodes.com/assets/Datasheets/AP63200-AP63201-AP63203-AP63205.pdf) les demande au plus près. Risque de parasites | Les coller à U1, liaison 12 V courte sur la face avant, vias de masse juste à côté |
| 4 | **Antenne au-dessus de la carte** | Le module est au ras du bord : la carte (sans cuivre) reste sous l'antenne. [Espressif](https://docs.espressif.com/projects/esp-hardware-design-guidelines/en/latest/esp32c6/pcb-layout-design.html) recommande que l'antenne dépasse | Raccourcir la carte d'environ 5,5 mm à droite ; garder 15 mm libres autour de l'antenne dans le boîtier, bande comprise |
| 5 | **Grille de Q1** | V<sub>GS</sub> limitée à ±20 V, mais D1 peut laisser passer jusqu'à 24,4 V lors d'une surtension | Diode Zener de 12 V entre grille et source ; R1 limite déjà le courant |

### Conséquences des 2 m de bande

Bande : 30 W au maximum, soit 2,5 A ; avec la carte, ~2,8 A (au lieu de ~2,1 A pour 1,5 m). En plus du fusible (point 2) :
- **Prise jack J1** : choisir une référence donnée pour 5 A.
- **MOSFET Q1** : l'AO3407A tient 3,5 A à 70 °C, mais chaufferait d'environ 0,4 W ; un modèle plus gros (famille AO4407) serait plus confortable.
- **Pistes 12 V** : 1,5 mm suffisent (~7 °C d'échauffement à 2,8 A d'après la formule IPC-2221).

### Améliorations conseillées

- **GPIO2** : 100 kΩ vers la masse, pour que la ligne de la bande ne flotte pas au démarrage.
- **Module (U3)** : vias de masse sous son plot central (aucun aujourd'hui) ; pas obligatoire, mais utile pour la chaleur.
- **USB** : emplacements de 22 à 33 Ω en série sur D+ et D−, prévus par Espressif.
- **C9 et C10** plus près de la broche 3V3 du module (~5 et ~7 mm aujourd'hui), le 100 nF en premier.

### Pas vérifié

- Brochages de l'AP2112K, du 74AHCT1G125, de l'USBLC6-2SC6 et de la SS14 : semblent corrects, mais pas comparés à leurs fiches.
- Prise jack, inductance et prise USB-C : références à choisir.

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

- **Fusible** : modèle provisoire, un 1210 agrandi à la taille d'un 1812, hauteur approximative ; à remplacer quand la référence sera choisie.

**Ordre conseillé :** fixer le boîtier d'abord. Les points 1, 3 et 4 obligent à refaire une partie du routage, et la taille de la carte en dépend aussi.

## À faire

- [ ] Relire cette fiche et le schéma (propriétaire)
- [x] Installer KiCad (2026-12-07) ; ses bibliothèques officielles suffisent, celle d'Espressif ne sert qu'à voir le module en 3D
- [ ] Vérifier chaque « à vérifier » dans les fiches techniques, choisir les références exactes (disponibles chez le fabricant de cartes)
- [x] Écrire le schéma (`lamp-board.kicad_sch`), passer le contrôle électrique (ERC) : 0 erreur (2026-12-07)
- [x] Préparer le circuit imprimé : empreintes, contour provisoire, placement par bloc, plan de masse, classes de pistes (2026-12-07)
- [x] Routage, contrôle des règles de fabrication (DRC) : 0 connexion manquante, 0 erreur de piste (2026-12-08)
- [x] Relire le circuit : liaisons, fiches techniques, routage (2026-12-26)
- [ ] Régler les 5 points de la relecture, trancher les améliorations conseillées, puis relancer ERC et DRC
- [ ] Ranger la sérigraphie
- [ ] Taille de la carte selon le boîtier (le routage sera alors à reprendre)
- [ ] Firmware : vérifier la table des partitions avec 4 Mo de flash
