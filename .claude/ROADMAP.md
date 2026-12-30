# Feuille de route

**Statut actuel :** la carte est arrivée (2026-11-19) : le firmware tourne, la lampe est appairée avec l'app Maison et se pilote depuis l'iPhone (allumage, luminosité, ambiances). Toutes les étapes jusqu'à 4f sont codées. La bande est branchée sur une plaque d'essai et passe le test des canaux (2026-12-06) ; couleurs et blancs depuis l'app Maison corrects, et la lampe tourne seule sur le LM2596, sans le Mac (2026-12-07).
**Prochaine étape :** tester avec la bande ce qui l'attendait encore (signaux d'état, ambiances, fondus) ; aussi : retour au dernier état après un redémarrage, maintien du bouton 5 s, perte du Wi-Fi. Il manque encore les condensateurs (1000 µF et 100 nF) et les fiches JST SM.

## Étapes

- [x] **1. `led_core` sur Mac** (apprendre les bases de Rust)
  - [x] Supprimer le dépôt git imbriqué `crates/core/.git`
  - [x] Dépôt git dédié à `project-led`
  - [x] Types de couleur : `Rgb` et pixel à 5 canaux `Rgbcct`
  - [x] Température de blanc (`ColorTemperature`, en mireds) et mélange chaud / froid (`WhiteChannels::mix`)
  - [x] Luminosité (`scale`)
  - [x] Teinte / saturation (`Hsv` → `Rgb` via `From`), comme le cluster Matter Color Control
  - [x] Correction gamma 2.2 (`gamma8`, `gamma_corrected`), appliquée en dernier avant la bande
  - [x] Transitions douces (`Transition`, avec `Easing` linéaire ou ease-in-out)
  - [x] Tests unitaires (`cargo test -p led_core`)
- [x] **2. Piloter la bande depuis le C6**
  - [x] Ajouter la cible `riscv32imac-unknown-none-elf` (`rustup`), installer `espflash` et `esp-generate` (pas besoin d'`espup` : il ne sert qu'aux puces Xtensa, pas au C6 qui est RISC-V)
  - [x] Créer le crate `firmware` (Embassy, logs par USB, `led_core` qui tourne sur la puce), hors workspace (ADR-0007)
  - [x] Premier flash sur la carte (2026-11-19) : ESP32-C6 v0.2, **8 Mo** confirmés ; `cargo run` démarre sans erreur
  - [x] Code pour la LED RGB de la carte (WS2812 sur GPIO8) via le RMT : `firmware/src/board_led.rs`, vérifiée sur la carte (2026-11-19)
  - [x] LED de la carte : remplace le tour de la roue chromatique par une **copie de la bande** résumée en une couleur (`frame_preview`, `rgb_preview`), pour tester sans bande, avec une respiration au rythme des vagues pour les signaux d'état (2026-11-19) ; à voir sur la carte
  - [x] Encodage WS2805 testé sur Mac : pixel → octets → bits → impulsions (`ws2805::encode`, `ws2805::timing`)
  - [x] Code de la bande : `firmware/src/strip.rs` (GPIO2, 30 pixels), avec un test des 5 canaux ; d'abord avec le RMT, puis en SPI2 + DMA (ADR-0017, image de 840 octets)
  - [x] Sur la vraie bande : test des canaux réussi (2026-12-06) ; ordre des couleurs **vert, rouge, bleu** (`PixelOrder`, `ColorOrder::Grb`), blancs dans l'ordre de la fiche, 30 pixels
- [x] **3. Wi-Fi**
  - [x] Connexion au réseau 2,4 GHz, reconnexion, DHCP (`esp-radio` + `embassy-net`). D'abord avec des identifiants lus à la compilation (ADR-0008), puis repris par Matter (ADR-0009) : `wifi.rs` a été retiré.
- [ ] **4. Matter** (lampe visible dans l'app Maison, ADR-0009)
  - [x] **4a.** `rs-matter-embassy` intégré : appairage par QR code via Bluetooth, Wi-Fi fourni par l'iPhone, lampe **On/Off** qui allume la bande en blanc 3000 K avec un fondu (`firmware/src/matter.rs`) ; compilé, pas encore testé sur la carte
  - [x] Sur la vraie carte : appairage avec l'app Maison et allumage / extinction depuis l'iPhone (2026-11-19)
  - [x] **4b.** Level Control et Color Control (luminosité, teinte/saturation, température), reliés à `led_core`
    - [x] `led_core::LightState` : allumage, luminosité, couleur (teinte/saturation ou température) → pixel, et conversions des échelles Matter (`matter_scale`)
    - [x] `matter.rs` : lampe *Extended Color Light* (Level Control, Color Control, Identify, Scenes) ; la bande suit un `LightState` ; compilé, pas encore testé sur la carte
    - [x] Transitions faites par `rs-matter`, lissées par la bande (ADR-0010 ; 200 ms depuis le 2026-11-20, `SMOOTHING_MS`)
  - [x] Sur la vraie carte : luminosité, couleurs et blancs depuis l'app Maison (2026-12-07, avec la bande)
  - [x] Lampe autonome : bande et carte alimentées par le LM2596, sans le Mac (2026-12-07)
  - [x] **4c.** Mémorisation de l'appairage et du dernier état en flash : partition NVS, `SeqMapKvBlobStore` (ADR-0011)
  - [x] Sur la vraie carte : la lampe reste appairée après un redémarrage et après un reflash (2026-11-25 : 2 *fabrics* relues, abonnement repris, connexion à l'Apple TV en ~7 s)
  - [ ] Sur la vraie carte : la lampe revient à son dernier état (allumée, couleur, luminosité) après un redémarrage
  - [x] **4d.** Bouton tactile local (TTP223 sur GPIO3) : appui = bascule via Matter, maintien 5 s au démarrage = oubli de l'appairage (ADR-0012)
  - [x] Sur la vraie carte : TTP223 branché (3V3, GND, GPIO3), un appui bascule la lampe et l'app Maison suit (2026-11-25)
  - [ ] Sur la vraie carte : maintien 5 s au démarrage (oubli de l'appairage)
  - [x] **4e.** Signaux d'état (voir la boîte à idées, ADR-0013)
    - [x] `led_core::effect` : `Scanner` (vague K2000), `blink_on`, `StatusSignal` (attente d'appairage, connexion au Wi-Fi, Wi-Fi perdu) ; testés sur Mac
    - [x] `firmware` : envoyer une image pixel par pixel à la bande (`Strip::show`)
    - [x] `firmware` : savoir quand Matter attend l'appairage (`has_fabrics`), rejoint le Wi-Fi ou l'a perdu (tâche utilisateur `WifiWatcher`), et afficher le signal ; compilé, pas encore testé
  - [x] Premier essai : le Wi-Fi était mal détecté (tâche utilisateur lancée dès le démarrage) ; corrigé, et vague bleue revue en « connecté » d'1 s (ADR-0015)
  - [ ] Sur la vraie carte avec la bande : vague rouge avant l'appairage, aller-retour bleu une fois connecté, alerte en coupant le Wi-Fi
  - [x] **4f.** Ambiances (voir la boîte à idées, ADR-0014)
    - [x] Exposition choisie : **un interrupteur Matter par ambiance** ; premières ambiances : Coucher de soleil, Aurore boréale, Feu de camp
    - [x] `led_core::ambiance` : les trois ambiances, dessinées pixel par pixel ; outils `gradient_at`, `ping_pong`, `smooth_noise`, `Rgbcct::lerp` ; testés sur Mac
    - [x] `firmware` : un interrupteur Matter par ambiance (endpoints 2 à 4), règles avec la lampe principale, fondu d'image de 0,8 s
    - [x] Quatrième ambiance, **Va-et-vient** (2026-12-06) : une lumière qui balaie la barre, d'une nouvelle couleur à chaque aller-retour (endpoint 5)
    - [x] Cinquième ambiance, **Test des pixels** (2026-12-30) : un pixel à la fois passe par toutes les couleurs et les deux blancs (endpoint 6) ; vue sur la bande, les 3 LED d'une section s'allument ensemble
  - [ ] Sur la vraie carte : les tuiles dans l'app Maison, leur renommage, les règles (une seule ambiance, couleur qui la quitte…)
- [ ] **Mises à jour par Wi-Fi** (ADR-0021)
  - [x] Étape 1 : deux emplacements pour le programme (`partitions.csv`), emplacement affiché au démarrage (2026-12-30)
  - [x] Sur la vraie carte : `Running from ota_0` dans les logs, et la lampe toujours appairée (2026-12-30)
  - [x] Étape 2 : protocole d'envoi et signature, testés sur le Mac (`crates/ota`, 2026-12-30)
  - [x] Étape 3 : réception dans la lampe (`update.rs`, `flash.rs`, `matter/wifi.rs`) et commande d'envoi sur le Mac (`crates/updater`) (2026-12-30)
  - [x] Sur la vraie carte : clé créée, flash par USB, puis première mise à jour par Wi-Fi, de 0.2.0 à 0.2.1 en 32 s (2026-12-30)
  - [ ] À regarder : une ambiance saccade-t-elle pendant l'envoi ? un envoi coupé reprend-il ?
  - [x] Étape 4 : retour à la version précédente si la nouvelle ne marche pas (`trial.rs`, firmware 0.3.0, 2026-12-30)
  - [x] Sur la vraie carte : 0.3.0 reçue par Wi-Fi, puis `updater crash-test` : la 0.3.1 plante, la lampe revient seule en 0.3.0 (2026-12-30)
  - [x] Sur la vraie carte : une mise à jour normale reçue par la 0.3.0, gardée après son essai et un redémarrage (2026-12-30)
  - [ ] Pas essayé : le chien de garde (programme figé, Wi-Fi jamais rejoint)
- [ ] **5. Boîtier** : tube acrylique, diffusion, dissipation thermique
  - [x] Emplacement de la carte : dans le pied, lampe debout (ADR-0020, 2026-12-26)
  - [x] Longueur : deux lampes de 2 m (40 pixels chacune), 1 m de bande en réserve (2026-12-26)
  - [x] Firmware : 40 pixels (`STRIP_PIXELS`), `DMA_TX_BYTES` calculé d'après ce nombre (image de 1 040 octets) (2026-12-26)
  - [x] Sur la vraie bande : le Va-et-vient parcourt les 40 pixels jusqu'au bout (2026-12-30)
  - [ ] Bloc 12 V 5 A par lampe, à confirmer après mesure de la consommation
  - [ ] Essai de diffusion (papier sulfurisé à 15, 20 et 30 mm de la bande), puis choix du tube
  - [x] Principe du pied : socle en acier et corps imprimé par un service en ligne (2026-12-26)
  - [ ] Pied : cotes, matière, emplacement du bouton tactile ; un premier exemplaire pour essai
- [ ] **6. Circuit imprimé** pour remplacer la plaque d'essai
  - [x] Alimentation : bloc 12 V externe sur le cordon, pas de 230 V dans la lampe (ADR-0018)
  - [x] Architecture : module ESP32-C6 et abaisseur 12 V → 5 V directement sur la carte, schéma en fichier KiCad (ADR-0019)
  - [x] Fiche de conception : blocs, composants proposés, liaisons (`hardware/lamp-board/README.md`)
  - [ ] Relecture de la fiche, références exactes des composants, brochages vérifiés dans les fiches techniques
  - [x] Installer KiCad (2026-12-07) ; ses bibliothèques officielles suffisent, celle d'Espressif ne sert qu'à voir le module en 3D
  - [x] Premier jet du schéma (`hardware/lamp-board/lamp-board.kicad_sch`) : 0 erreur au contrôle électrique, liaisons vérifiées (2026-12-07)
  - [x] Circuit imprimé préparé : empreintes, contour provisoire 80 × 30 mm, placement par bloc, plan de masse, classes de pistes ; parité avec le schéma vérifiée (2026-12-07)
  - [x] Routage : toutes les pistes, DRC sans connexion manquante ni erreur de piste (2026-12-08)
  - [x] Relecture du circuit : liaisons justes, 5 points à régler avant la commande (2026-12-26, voir la fiche)
  - [x] Corrections de la relecture : carte version 0.2, replacée et reroutée (2026-12-26)
  - [x] Entrée 12 V : prise jack vissée dans le pied, bornier 2 points sur la carte (version 0.3, 2026-12-26)
  - [x] Prise jack, fusible, MOSFET et Zener validés ; quatre derniers brochages vérifiés (2026-12-26)
  - [x] Une référence exacte proposée pour chaque pièce (2026-12-26)
  - [x] Références validées ; tour du module conforme à la fiche d'Espressif, C9 passé à 22 µF (2026-12-26)
  - [x] Firmware : tient dans les 4 Mo de flash du module (2,08 Mo, 50 % ; 2026-12-26)
  - [ ] Taille définitive et trous de fixation selon le pied, puis commande

## Relecture du code (après les premiers essais)

- [x] 1. Ménage des logs et rustines de la chasse au bug de la LED
- [x] 2. La scène dans `led_core` (`Scene<N>`), testée sur le Mac
- [x] 3. Lenteur de l'envoi à la bande (~100 ms par image) : la bande passe au SPI + DMA (ADR-0017) ; 3,5 ms mesurées sur la carte
- [x] 4. Relecture du reste : `matter.rs` découpé en un dossier `matter/` de 9 petits modules, quelques simplifications

## À essayer sur la carte (firmware du 2026-12-23)

- [x] Démarrage sans test des canaux (2026-12-30)
- [ ] Retour rapide au dernier état
- [x] La lampe déjà appairée le reste (son numéro de série a changé) (2026-12-30)
- [ ] Redémarrage 3 s après une panique (en provoquer une exprès)

## Questions ouvertes

- **Lampe « injoignable » après un redémarrage** (le temps que l'Apple TV se réabonne) : raccourci par `persistent-subscriptions` et `case-resumption` (2026-11-20) : la lampe reprend l'abonnement au démarrage (`Resumed persisted subscription`) et la connexion avec l'Apple TV revient **~8 s** après le démarrage, contre 1,5 à 2 min avant. L'afficher sur la lampe n'est pas possible aujourd'hui : `rs-matter` garde la table des abonnements privée (`MatterStack::state`). Piste : proposer un accès en lecture en amont.

- **Envoi à la bande très lent** (mesuré sur la carte le 2026-11-20) : ~100 ms par image avec le RMT, dont la mémoire de 48 impulsions était rechargée par notre tâche. Corrigé en passant au SPI + DMA (ADR-0017) : 3,5 ms par image mesurées ; à vérifier avec la vraie bande que le WS2805 accepte les timings (un analyseur logique sur GPIO2 permettrait de le voir avant).

- **Sélecteur de couleur de l'app Maison** : un clic au bord du spectre ramène le curseur vers le centre (essai du 2026-11-19). La lampe reçoit bien la **saturation maximale** (254) : c'est l'app qui replace son curseur. (La LED qui ne suivait pas les couleurs était un autre bug, corrigé le 2026-11-20 : `fade_done`.)
- **Appairage perdu après un reflash** (essai du 2026-11-19 : *fabric* non relue, « Device is not commissioned yet ») : **pas reproduit** le 2026-11-25. Reflash avec `ESP_LOG="info,rs_matter_embassy::persist=debug"` : 13 clés en flash, les 2 *fabrics* relues (`Loaded fabric 1` et `2`), « Device is already commissioned », abonnement repris. Cause du 19 non retrouvée ; hypothèse : un appairage dont la fin n'avait pas été validée (le Wi-Fi est enregistré tout de suite, la *fabric* seulement à la fin). Si ça revient : relancer avec ces logs (`docs/mise-en-route.md`, section 9).
- **Interrupteurs d'ambiance lents à s'éteindre dans l'app Maison** (3-4 s, essai du 2026-11-21) quand c'est la lampe qui les éteint (autre ambiance, nouvelle couleur). Côté lampe, `rs-matter` envoie le rapport sans attendre (`min_int_secs: 0`) et la veille du Wi-Fi est coupée. **Mesuré avec les logs horodatés** : l'Apple TV accuse réception du rapport « interrupteur éteint » moins de 0,1 s après la commande. Et un appui sur le bouton tactile (changement venu de la lampe, sans action dans l'app) s'affiche **instantanément** dans l'app Maison (2026-11-25) : le relais Apple TV → iPhone est donc rapide. Hypothèse : l'app Maison garde son propre affichage quelques secondes après une commande, avant d'accepter les mises à jour de l'accessoire touché. Rien à faire côté firmware.
- **Noms dans l'app Maison** : l'accessoire s'appelle « Matter Accessory » et ses 5 lumières « Lumière » à « Lumière 5 ». L'app Maison semble ignorer les noms d'endpoint de Matter (Fixed Label / User Label) : les renommer à la main pour l'instant.

- Bande reçue : consommation réelle en W/m ? (annoncée : 15 W/m, alimentation de 36 W commandée)
- Températures réelles des blancs de la bande : 3000 K / 6500 K d'après l'annonce (`STRIP_WHITE_CHANNELS`) ; à comparer à l'œil avec une ampoule connue ?
- ~~Génération de l'Apple TV 4K (Thread possible ou non) ?~~ 3ᵉ génération 128 Go avec Ethernet (A2843, 2026-12-07) : routeur de bordure Thread, donc **Matter sur Thread possible** avec la C6, sans autre matériel. Les lampes restent en Wi-Fi pour l'instant : Thread n'aiderait pas à synchroniser les ambiances entre lampes, il faudra de toute façon un canal à nous (cf. projet master/slave).
- Boîtier : lampe debout, carte dans le pied, deux exemplaires de 2 m (ADR-0020) ; tube et cotes du pied encore à choisir. Contraintes connues : pas de métal autour de l'antenne, et la **prise USB-C accessible à l'arrière** de la lampe, pour le débogage (logs avec `cargo run`, reflash).
- L'app Maison envoie-t-elle les couleurs en teinte/saturation ou en XY ? (Les deux sont gérés, XY via `rs-matter`.) Accepte-t-elle la lampe sans le cluster Groups (ADR-0010) ?
- ~~4 Mo de flash suffisent-ils pour le firmware Matter ?~~ Oui (2026-12-26) : 2,08 Mo en `--release`, 50 % de la place.
- Module de la carte finale : passer en 8 Mo (ESP32-C6-MINI-1-H8) pour les mises à jour par Wi-Fi (ADR-0021) ? Prix, stock et pose à vérifier, à décider avant de commander.
- ~~Les 24 Ko de la partition NVS suffisent-ils aux données Matter ?~~ Oui (2026-11-25) : ~3 Ko de données pour 13 clés, dont les 2 *fabrics* (1155 et 1170 octets) et l'abonnement (526 octets). (ADR-0011)

## Idées pour plus tard

### Boîte à idées : signaux lumineux d'état

Fait (étape 4e). Revu après le premier essai (ADR-0015) : la vague bleue devient un aller-retour d'1 s quand tout est connecté.

- **En attente de configuration** (premier démarrage, avant l'appairage Bluetooth) : une vague **rouge** qui va et vient le long de la barre, façon K2000 (*Larson scanner*).
- **Première connexion au Wi-Fi** (juste après la configuration Bluetooth) : la même vague, en **bleu**.
- **Wi-Fi perdu** : le **premier pixel** (3 LEDs) clignote en rouge, le reste de la barre garde ses dernières couleurs.

### Boîte à idées : pixels et ambiances

Matter (et l'app Maison) ne connaît qu'**une couleur par endpoint** : pas de dégradé ni de réglage par pixel (à revérifier avec les nouvelles versions de Matter). Zigbee n'y changerait rien (le dégradé Hue est propriétaire, Maison ne parle pas Zigbee, pas de pile Zigbee mûre en Rust). Pistes, combinables :

- **(Fait : étape 4f, ADR-0014.)** **Ambiances prédéfinies** calculées dans la lampe, pixel par pixel (« Coucher de soleil », « Aurore »…), exposées chacune comme un **interrupteur Matter** en plus : utilisables dans les scènes, automatisations et avec Siri. Alternative : le cluster *Mode Select*, si l'app Maison l'affiche (à vérifier).
- **Effets autour de la couleur choisie** dans Maison (dégradé, vague, respiration), dans `led_core`.
- **Plusieurs segments = plusieurs endpoints** (ex. 3 zones de 10 pixels) : natif, mais 3 tuiles pour une barre.
- **Canal à nous** pour le contrôle fin : le projet master/slave. (Une page web sur la lampe a été écartée le 2026-12-07 : l'app Maison montre déjà l'état et les ambiances, le débogage passe par l'USB-C, et `rs-matter-embassy` ne donne pas accès au TCP sans patch.)
- Préalable commun : une fonction de rendu « état → 40 pixels » dans `led_core`.

### Autres idées

- Projet séparé **master/slave** : un master sert de pont (et de *pont Matter*), les slaves le suivent en ESP-NOW. Réutilise `led_core` et `ws2805`.
- Matter sur Thread.
- Effets dynamiques et dégradés le long de la barre (façon Hue Gradient).
- **Hors de ce projet** (qui s'arrête à la v1 avec la bande WS2805) : une bande RGBCW maison, avec **une puce par LED** (puces WS2805 seules et LED 5050 « 5 en 1 » sur un circuit imprimé à dessiner). Aucune bande du commerce ne le propose. Point à vérifier : la tension (en 12 V, une puce pour une seule LED chauffe). `led_core` et `ws2805` resserviraient tels quels.
