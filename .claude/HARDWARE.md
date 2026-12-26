# Matériel

## Nomenclature (par lampe)

| Élément | Détail | Statut |
|---|---|---|
| Microcontrôleur | **Waveshare ESP32-C6-DEV-KIT-N8** (module ESP32-C6-WROOM-1, 8 Mo de flash), voir ci-dessous | ✅ reçu, testé (2026-11-19) |
| Bande LED | **SEZO WS2805 RGBCCT** (AliExpress), DC12V, IP30, **5 m** (deux lampes de 2 m, 1 m de réserve) : 60 LEDs/m, **1 puce pour 3 LEDs** (20 pixels/m, soit **40 pixels** par lampe de 2 m ; le firmware en pilote encore 30, coupe tous les 50 mm), **15 W/m**, ruban de 10 mm, blancs **3000 K / 6500 K** (photos de l'annonce), connecteur JST SM 4 broches | ✅ reçue, testée sur la plaque d'essai (2026-12-06) |
| Alimentation | LED driver ultra-mince **12 V 36 W** (3 A), 230 V raccordé au bornier : suffisante pour 1,5 m (22,5 W au maximum, ~40 % de marge), presque sans marge pour 2 m (30 W, plus la carte) | ✅ reçue (2026-12-06) ; pour le banc d'essai : la lampe finale prendra un bloc 12 V externe avec cordon (ADR-0018) |
| Abaisseur de tension | Module **LM2596** réglable (entrée 3 à 40 V, sortie 1,5 à 35 V), sortie **réglée à 5,0 V au multimètre avant de brancher la carte** : 12 V → 5 V pour l'ESP32 et le 74AHCT125 | ✅ acheté |
| Adaptateur de niveau | **74AHCT125** en DIP-14, alimenté en 5 V, sur la ligne de données (brochage dans *Câblage*) | ✅ reçu, testé (2026-12-06) |
| Résistance | ~330 Ω en série sur la ligne de données | ✅ en place |
| Condensateur | ~1000 µF / 16 V minimum, sur l'alimentation de la bande (patte − au GND) | ❌ à acheter |
| Condensateur | 100 nF entre VCC et GND du 74AHCT125, au plus près de la puce | ❌ à acheter |
| Bouton | Capteur tactile **TTP223**, alimenté en **3,3 V**, sortie sur GPIO3 (ADR-0012) | ✅ testé sur la carte (2026-11-25) |
| Boîtier | Tube acrylique diffusant sur un pied qui contient la carte (ADR-0020) | ❌ à dessiner |

## Carte de développement : Waveshare ESP32-C6-DEV-KIT-N8

- Réf. Waveshare SKU 25723, part no. `ESP32-C6-DEV-KIT-N8`.
- Module **ESP32-C6-WROOM-1** : « NX » sur l'annonce et la photo désigne toute la série (X = taille de flash, N8 ou N16). La version reçue a bien **8 Mo** (vérifié avec `espflash board-info` le 2026-11-19 : ESP32-C6 révision v0.2, quartz 40 MHz, Wi-Fi 6, BT 5, chiffrement de la flash désactivé).
- **Brochage compatible ESP32-C6-DevKitC-1** : la doc Espressif et les exemples `esp-hal` s'appliquent.
- **Une seule prise USB-C**, avec un hub interne (CH334) qui donne à la fois l'USB natif de la puce (flash, logs, débogage JTAG) et un port série via un CH343.
- **Barrettes de broches à souder** (la version `-M` les a déjà soudées).
- LED RGB intégrée sur **GPIO8**, confirmée sur la carte reçue (2026-11-19). À confirmer : boutons Boot / Reset, type d'antenne.

### Broches

- **À éviter :**
  - GPIO4, 5, 8, 9 et 15, broches de démarrage (*strapping*) ;
  - GPIO12 et 13, USB ;
  - GPIO16 et 17, UART ;
  - GPIO0 et 1, quartz 32 kHz s'il est utilisé.
- **Données de la bande : GPIO2** (choix provisoire), sortie MOSI du SPI2 avec DMA (ADR-0017). Sur le brochage DevKitC, GPIO2 est en bout de barrette, à côté du 5V et du GND, pratique pour câbler l'adaptateur de niveau ; à confirmer sur la carte Waveshare. Autres candidates : GPIO6, 7, 10, 11, 18 à 23.
- **Bouton tactile (TTP223) : GPIO3** (choix provisoire, à côté de GPIO2), en entrée avec *pull-down* interne.
- **LED RGB de la carte : GPIO8** (canal RMT 0), confirmé sur la carte le 2026-11-19. C'est un clone de WS2812 qui attend l'ordre **rouge, vert, bleu** (`ColorOrder::Rgb`), et non vert, rouge, bleu comme la WS2812 d'origine : avec l'ordre standard, le rouge s'affichait en vert.

### Alimentation pendant le développement

L'USB, la broche 5V et la broche 3V3 sont **trois alimentations mutuellement exclusives**. N'en brancher qu'une à la fois.

Pendant le dev, la carte est alimentée **par l'USB** et la bande par le 12 V. Les deux partagent **seulement la masse (GND)**. L'abaisseur ne sera relié à la broche 5V que dans la lampe finale, sans USB.

### Pour la lampe finale

- Candidate plus compacte : **Waveshare ESP32-C6-Zero** (puce C6FH4, **4 Mo** de flash). Il faudra vérifier que le firmware Matter y tient.
- Antenne : la carte est dans le pied (ADR-0020) ; éviter le métal, lest compris, à moins de 15 mm de l'antenne intégrée. Le plastique et l'acrylique ne gênent pas.
- **Prise USB-C accessible à l'arrière** de la lampe (choix du propriétaire, 2026-12-07) : c'est par là qu'on lit les logs et qu'on reflashe, il n'y aura pas de page web de débogage.

## Côté maison

- iPhone sous iOS 16.1 ou plus
- **Apple TV 4K** comme concentrateur (✅ en ma possession) : 3ᵉ génération 128 Go avec Ethernet, modèle **A2843**, routeur de bordure **Thread**
- Wi-Fi 2,4 GHz

## Câblage

```
12 V ──┬──────────────────────────────► bande +12 V
       │   [1000 µF entre +12 V et GND]
       └─► abaisseur ─► 5 V ─► ESP32 (5V) et 74AHCT125 (VCC)

ESP32 GPIO2 ─► 74AHCT125 (entrée → sortie) ─► 330 Ω ─► bande DIN

ESP32 3V3 ─► TTP223 VCC     TTP223 I/O ─► ESP32 GPIO3     TTP223 GND ─► GND

bande BIN ─► GND (premier pixel : pas de signal de secours)

GND : COMMUNE entre l'alim, l'ESP32, le 74AHCT125, le TTP223 et la bande
```

Pendant le développement, la carte est alimentée par l'USB : sa broche 5V *donne* le 5 V au 74AHCT125, et l'abaisseur n'est pas branché. En version autonome (USB débranché), la sortie de l'abaisseur alimente la broche 5V de la carte.

**Brochage du 74AHCT125 (DIP-14)** : encoche à gauche, patte 1 en bas à gauche, numéros dans le sens inverse des aiguilles d'une montre. Une seule porte sert (la 1) ; les entrées des trois autres vont à la masse (une entrée CMOS ne reste jamais en l'air), leurs sorties restent libres.

| Pattes | Rôle | Branchement |
|---|---|---|
| 14 | VCC | 5V (+ 100 nF vers GND) |
| 7 | GND | GND |
| 1 | 1OE (activation, active à 0) | GND |
| 2 | 1A (entrée) | GPIO2 |
| 3 | 1Y (sortie) | 330 Ω → DIN de la bande |
| 4, 5, 9, 10, 12, 13 | entrées des portes 2 à 4 | GND |
| 6, 8, 11 | sorties des portes 2 à 4 | **rien** (ne jamais les relier) |

Sur une plaque d'essai, **relier le rail GND du haut à celui du bas** (et les deux moitiés d'un rail s'il est coupé au milieu) : sinon une partie des masses reste en l'air.

## Protocole de la bande (fiche technique WS2805)

- **Broches de la bande** (annonce SEZO) : **12V / DIN / BIN / GND**. BIN est la ligne de secours (le signal saute un pixel en panne) : sur le premier pixel, il n'a rien à recevoir et est relié à **GND** (comme le recommandent les fiches des WS2813 / WS2815), ce qui marche sur la bande reçue.
- 40 bits par pixel, dans l'ordre **R, G, B, W1, W2**, bit de poids fort en premier.
- Bit 0 : haut 220 à 380 ns. Bit 1 : haut 580 à 1000 ns. Bas : 580 à 1000 ns dans les deux cas. Période d'un bit ≥ 1,25 µs.
- Reset (affichage) : ligne basse pendant plus de 280 µs.
- Valeurs retenues : `ws2805::Timing::WS2805`.
- **Ordre des couleurs de la bande reçue : vert, rouge, bleu** (`ColorOrder::Grb`), et non rouge, vert, bleu comme le dit la fiche technique : au test des canaux du 2026-12-06, le rouge s'affichait en vert et inversement. Blancs dans l'ordre de la fiche : **W1 = blanc chaud**, W2 = blanc froid (`WhiteOrder::WarmFirst`). Les 30 pixels (1,5 m) s'allument bien.
- **Test des canaux** (`cargo run --release --features channel-test`, depuis `crates/firmware`) **:** le firmware allume toute la bande un canal à la fois, 1 s chacun (~25 %), et écrit dans les logs le canal attendu : rouge, vert, bleu, blanc chaud, blanc froid, éteint. Si la bande montre autre chose, l'ordre diffère : changer `STRIP_ORDER` dans `firmware/src/main.rs` (`colors` pour R, G, B, `whites` pour les deux blancs).

## Pièges connus

- **Abaisseur de tension ≠ adaptateur de niveau.** L'abaisseur alimente l'ESP32. Le signal de données sort en 3,3 V et doit être remonté à 5 V, sinon on risque des LEDs qui clignotent de façon aléatoire.
- **Masse commune obligatoire**, sinon le signal de données n'a pas de référence.
- Le C6 ne capte que le Wi-Fi **2,4 GHz**.
- Câble USB-C **data**, pas un câble charge seule.
- Ne **jamais** alimenter la carte par l'USB et par la broche 5V en même temps.
- **TTP223 en 3,3 V, pas en 5 V** : sa sortie suit sa tension d'alimentation, et les broches du C6 ne supportent pas le 5 V.
- **Mode du TTP223** : le code attend le mode par défaut (sortie haute tant qu'on touche, cavaliers A et B ouverts). Certains modules sont vendus réglés autrement : vérifier les deux pastilles à souder au dos.
