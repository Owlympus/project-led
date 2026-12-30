# Installation et mise en route

Ce guide va de zéro (un Mac sans Rust) jusqu'à une lampe appairée dans l'app Maison de l'iPhone. Il suit l'état actuel du projet et s'enrichira au fil des étapes (voir [ROADMAP](../.claude/ROADMAP.md)).

> **Statut :** guide suivi sur la vraie carte et la vraie bande (flash, appairage, test des canaux, couleurs et blancs). Pas encore vérifiés : les signaux d'état et les ambiances sur la bande, le retour au dernier état après un redémarrage, le maintien du bouton 5 s et la perte du Wi-Fi.

## 1. Ce qu'il faut

**Sur le Mac**
- macOS avec les outils en ligne de commande d'Apple (`git`) : `xcode-select --install` s'ils manquent.
- Une connexion internet (pour télécharger Rust et les dépendances).

**Matériel**
- Une carte **Waveshare ESP32-C6-DEV-KIT-N8** (voir [HARDWARE](../.claude/HARDWARE.md)).
- Un câble **USB-C data** (un câble « charge seule » ne laisse passer que le courant : la carte s'allume, mais le Mac ne la voit pas).
- Pour la bande : la liste complète et le câblage sont dans [HARDWARE](../.claude/HARDWARE.md). Pas nécessaire pour les premiers essais.

## 2. Installer Rust et les outils

À faire une seule fois.

1. **Rust** (via `rustup`, le gestionnaire de versions de Rust, un peu comme `phpenv`) :

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

   Puis ouvrir un nouveau terminal (pour que `cargo` soit dans le `PATH`) et vérifier :

   ```bash
   rustc --version
   ```

2. **La cible du C6.** Le Mac compile pour lui-même (`aarch64-apple-darwin`) ; pour le C6, une puce RISC-V sans système d'exploitation, il faut ajouter sa cible :

   ```bash
   rustup target add riscv32imac-unknown-none-elf
   ```

3. **`espflash`**, qui envoie le programme sur la carte et affiche ses logs :

   ```bash
   cargo install espflash --locked
   ```

4. *(Facultatif)* **`esp-generate`**, le générateur de projets ESP en Rust. Il a servi à créer `crates/firmware` ; inutile pour travailler sur le projet.

   ```bash
   cargo install esp-generate --locked
   ```

Pas besoin d'`espup` : il ne sert qu'aux anciennes puces ESP32 (architecture Xtensa), pas au C6.

## 3. Récupérer le projet et lancer les tests

```bash
git clone https://github.com/Owlympus/project-led.git
cd project-led
cargo test
```

`cargo test` compile et teste **sur le Mac** les crates indépendants du matériel (`led_core`, `ws2805`, `ota`) et la commande de mise à jour (`updater`). Tout doit passer, sans carte branchée.

Le dépôt contient deux projets Cargo (voir [ADR-0007](../.claude/decisions/0007-firmware-hors-workspace.md)) :

| Dossier | Ce que c'est | Où lancer les commandes |
|---|---|---|
| racine | `led_core`, `ws2805`, `ota` et `updater`, testés sur le Mac | `project-led/` |
| `crates/firmware` | le programme du C6 | `project-led/crates/firmware/` |

## 4. Compiler le firmware

```bash
cd crates/firmware
cargo build
```

La première compilation est longue (plusieurs minutes) : Cargo télécharge et compile toutes les dépendances, nombreuses depuis Matter. Les suivantes ne recompilent que ce qui a changé et ne prennent que quelques secondes. (`cargo clean` efface ces fichiers de compilation, plusieurs Go, quand on veut faire de la place.)

## 5. Brancher la carte

1. Brancher la carte au Mac en USB-C.
2. Vérifier que le Mac la voit et qu'elle a bien **8 Mo** de flash :

   ```bash
   espflash board-info
   ```

   S'il y a plusieurs ports série, `espflash` demande lequel choisir : prendre celui qui contient `usbmodem`.

## 6. Flasher et voir les logs

Depuis `crates/firmware` :

```bash
cargo run
```

`cargo run` compile, écrit le programme dans la flash de la carte, puis affiche ses logs. `Ctrl+C` pour quitter (le programme continue de tourner sur la carte).

Ce qu'on doit voir :
- dans les logs : `Embassy started`, `RMT at 80000000 Hz` et un `heartbeat #…` toutes les 2 s ;
- un **QR code** dessiné dans les logs, pour l'appairage (étape suivante) ;
- sur la carte : la **LED RGB imite la bande**, résumée en une couleur : une **respiration rouge** (2 s) tant que la lampe attend l'appairage, une **respiration bleue** d'1 s une fois connectée, un **clignotement rouge** si le Wi-Fi est perdu, et ensuite la couleur ou la teinte moyenne de l'ambiance réglée dans l'app Maison. Pratique pour tester sans bande.

`cargo run --release` produit un programme optimisé, plus petit et plus rapide (la compilation est plus longue).

Pour plus de détails dans les logs : `ESP_LOG=debug cargo run` (le niveau par défaut, `info`, est réglé dans `.cargo/esp-config.toml`). Pour ne voir que les détails de notre firmware (couleurs reçues de Matter, changements de la bande) sans le flot de `rs-matter` :

```bash
ESP_LOG="info,firmware=debug" cargo run
```

Chaque ligne de log commence par le temps écoulé depuis le démarrage de la puce, en millisecondes : `INFO (12345) - …`. Pratique pour chronométrer un échange avec l'Apple TV. Pour voir aussi les messages Matter envoyés et reçus (rapports d'abonnement, accusés de réception), très bavard :

```bash
ESP_LOG="info,firmware=debug,rs_matter=debug" cargo run --release
```

Côté Apple, l'app **Console** du Mac affiche en direct les logs d'un iPhone branché en USB (filtrer sur le processus `homed`, qui gère l'app Maison).

## 7. Appairer la lampe avec l'app Maison

La lampe est un appareil **Matter** ([ADR-0009](../.claude/decisions/0009-matter-avec-rs-matter-embassy.md)). Il faut un concentrateur domestique (ici l'**Apple TV**) et l'iPhone sur le même réseau Wi-Fi **2,4 GHz** (le C6 ne capte pas le 5 GHz ; un réseau qui mélange les deux bandes convient).

1. Lancer `cargo run` et garder les logs ouverts : la lampe attend l'appairage par **Bluetooth**. Si la bande est branchée, une **vague rouge** va et vient pour le signaler.
2. Sur l'iPhone, app **Maison** → **+** → **Ajouter un accessoire**.
3. Scanner le QR code affiché dans les logs. Si le scan ne marche pas, choisir « Plus d'options » et saisir le code de test **3497-011-2332**.
4. L'app prévient que l'accessoire n'est **pas certifié** (normal : on utilise les certificats de test de Matter) → **Ajouter quand même**.
5. L'iPhone transmet le nom et le mot de passe du Wi-Fi à la lampe, qui s'y connecte toute seule. On voit le déroulé dans les logs (`Wi-Fi: up`) ; sur la bande, un **aller-retour bleu** une fois connectée.
6. Une fois ajoutée, la lampe « Lampe barre » se pilote depuis l'app : allumage et extinction (avec un fondu), luminosité, couleurs et blancs. Au premier allumage, elle part en blanc chaud (3000 K) à mi-luminosité ; les logs affichent `Matter: light on` / `Matter: light off`.

L'appairage et le dernier état de la lampe sont **gardés en flash** ([ADR-0011](../.claude/decisions/0011-sauvegarde-matter-en-flash.md)) : après un redémarrage ou un nouveau `cargo run`, la lampe est toujours dans l'app Maison et revient comme elle était.

Après un redémarrage, l'app Maison peut afficher la lampe **« injoignable »** quelques secondes, le temps que l'Apple TV la retrouve : elle se réabonne à ses changements (log `Subscription … primed`). Les abonnements sont gardés en flash et repris au démarrage (options `persistent-subscriptions` et `case-resumption` de `rs-matter-embassy`), ce qui raccourcit nettement cette attente ; le tout premier démarrage après leur activation reste lent, faute d'abonnement enregistré.

**Repartir de zéro** (par exemple si la lampe a été supprimée de l'app Maison et n'est plus proposée à l'ajout) : il faut effacer la partition où Matter range ses données. Deux façons :
- avec le **bouton tactile** (s'il est branché) : le maintenir en branchant la lampe, et le garder **5 s** jusqu'au message `the pairing will be forgotten` dans les logs ([ADR-0012](../.claude/decisions/0012-bouton-tactile.md)) ;
- depuis le Mac, puis relancer `cargo run` pour retrouver le QR code. Cette partition (NVS) fait 24 Ko à l'adresse 0x9000 (voir `crates/firmware/partitions.csv`) :

```bash
espflash erase-region 0x9000 0x6000
```

**Dans l'app Maison**, l'accessoire s'appelle « Matter Accessory » et contient **6 lumières** nommées « Lumière » à « Lumière 6 », dans un ordre quelconque : celle qui a un sélecteur de couleur est la lampe, les cinq interrupteurs sont les **ambiances** ([ADR-0014](../.claude/decisions/0014-interrupteurs-ambiance.md)). L'app Maison ignore les noms que Matter pourrait leur donner : les **renommer** à la main. Pour savoir quel interrupteur est quelle ambiance, en allumer un et regarder le log `ambiance on: …`. En allumer un affiche l'ambiance à la luminosité de la lampe (et allume la lampe si besoin) ; l'éteindre **éteint la lampe** ([ADR-0016](../.claude/decisions/0016-quitter-une-ambiance.md)) ; choisir une couleur pour la lampe quitte l'ambiance, lampe allumée.

Avec le bouton tactile, un **appui** allume ou éteint la lampe ; l'app Maison suit.

Si le Wi-Fi tombe, le **premier pixel** de la bande clignote en rouge (log `Wi-Fi: down`) ; le reste garde sa couleur ([ADR-0015](../.claude/decisions/0015-signaux-etat-revus.md)).

## 8. Brancher la bande LED

Avant de brancher quoi que ce soit en 12 V, relire [HARDWARE](../.claude/HARDWARE.md), sections *Câblage* et *Pièges connus*. En résumé :
- la carte reste alimentée par l'USB, la bande par le 12 V : **seule la masse (GND) est commune** ;
- les données partent de **GPIO2**, passent par l'adaptateur de niveau 74AHCT125 puis une résistance de 330 Ω, et arrivent sur l'entrée **DIN** de la bande ;
- un condensateur de 1000 µF entre +12 V et GND de la bande.

Pour vérifier une nouvelle bande, lancer le **test des canaux** (il ne tourne plus à chaque démarrage) :

```bash
cargo run --release --features channel-test
```

Au démarrage, toute la bande s'allume en rouge, vert, bleu, blanc chaud, blanc froid puis s'éteint, 1 s chacun, et les logs annoncent la couleur attendue. Si la bande montre autre chose, la marche à suivre est dans [HARDWARE](../.claude/HARDWARE.md), section *Protocole de la bande*.

## 9. Mettre à jour par Wi-Fi

> **Statut :** essayé sur la vraie carte (2 Mo envoyés en 32 s). Retour automatique à la version précédente vérifié avec un programme qui plante ; pas encore avec un programme figé ou sans Wi-Fi.

Une fois la lampe préparée, plus besoin de câble pour changer son programme ([ADR-0021](../.claude/decisions/0021-mises-a-jour-par-wifi.md)). Toutes les commandes `updater` se lancent depuis la racine du projet.

**Une seule fois :**

1. Créer la clé qui signe les mises à jour. La lampe n'acceptera que les programmes signés avec elle :

   ```bash
   cargo run -p updater -- key
   ```

   La clé secrète reste sur le Mac (`~/.config/project-led/update-key`) : ne pas la mettre dans le dépôt, et en garder une copie en lieu sûr. La clé publique va dans `crates/firmware/update-key.pub`, à commiter.

2. Flasher chaque lampe par USB, pour qu'elle connaisse la clé publique (section 6). Les logs doivent dire `Updates: running version …`.

**À chaque mise à jour :**

1. Augmenter `version` dans `crates/firmware/Cargo.toml` (la lampe refuse une version qui n'est pas plus récente).
2. Envoyer, depuis le même réseau que la lampe :

   ```bash
   cargo run -p updater -- send
   ```

   La commande compile, trouve la lampe, envoie, puis attend qu'elle redémarre et annonce la nouvelle version.

La nouvelle version est d'abord **à l'essai** : si elle plante, se fige ou ne rejoint pas le Wi-Fi en 2 min, la lampe revient seule à la précédente. Ne pas la débrancher pendant les 30 premières secondes, sinon elle y revient aussi (il suffit alors de renvoyer la mise à jour).

Pour vérifier ce filet de sécurité, cette commande envoie exprès un programme qui plante, et attend le retour de l'ancien (firmware 0.3.0 ou plus sur la lampe, et `version` augmentée) :

```bash
cargo run -p updater -- crash-test
```

Avec plusieurs lampes, `cargo run -p updater -- find` donne leur adresse ; ajouter celle de la lampe à mettre à jour après `send`.

Un envoi coupé ne casse rien : la lampe garde son programme, et relancer la commande reprend où elle en était.

## 10. En cas de problème

| Symptôme | Piste |
|---|---|
| `error: a bin target must be available for cargo run` | Commande lancée depuis la racine du projet : le firmware est hors du workspace. Faire d'abord `cd crates/firmware`. |
| `espflash` ne trouve aucun port | Câble charge seule ? Essayer un autre câble, un autre port USB du Mac. |
| Le flash échoue ou reste bloqué | Passer la carte en mode téléchargement : maintenir **BOOT**, appuyer sur **RESET**, relâcher **BOOT**, puis relancer `cargo run`. |
| `error[E0463]: can't find crate for core` | La cible n'est pas installée : `rustup target add riscv32imac-unknown-none-elf`. |
| L'app Maison ne trouve pas la lampe | Bluetooth de l'iPhone activé ? Lampe déjà appairée (pas de QR code dans les logs) : la supprimer de l'app, effacer la partition NVS (voir la section 7), puis recommencer. |
| La lampe a oublié son appairage (QR code dans les logs après un redémarrage) | Relancer avec les détails de la sauvegarde : `ESP_LOG="info,rs_matter_embassy::persist=debug" cargo run --release`. On doit voir `Found N keys in storage`, `Blob 1: loaded Some(…) bytes`, `Loaded fabric 1 …` puis `Device is already commissioned`. Une ligne `ERROR … cannot be loaded` ou `failure to persist` dit quelle clé pose problème. |
| L'appairage échoue à l'étape du Wi-Fi | Réseau 5 GHz seulement, ou WPA3 seul. |
| La lampe redémarre en boucle (`Restarting in 3 s` dans les logs) | Le programme panique : la cause est écrite juste au-dessus de cette ligne. |
| Panique au démarrage de Matter (*bump allocator*) | Augmenter `BUMP_SIZE` dans `crates/firmware/src/matter/mod.rs`. |
| Rouge et vert inversés sur la bande (ou les deux blancs) | Régler `STRIP_ORDER` dans `crates/firmware/src/main.rs` (voir HARDWARE, *Protocole de la bande*). |
| `updater` ne trouve pas la lampe | Le message d'erreur liste les vérifications. Sinon, donner son adresse : `send 192.168.…` (visible dans l'interface de la box). |
| Après `espflash monitor`, aucun log et la lampe ne répond plus | La puce est sans doute restée en mode téléchargement (vu une fois) : appuyer sur **RESET**. |
| Après une mise à jour par Wi-Fi, la lampe redémarre en boucle | Attendre 3 min qu'elle revienne à la version précédente. Sinon, la reflasher par USB (section 6) : elle repart sur ce programme-là. |
| La bande clignote au hasard | Adaptateur de niveau absent ou masse non commune (voir HARDWARE, *Pièges connus*). |

## 11. Avant de commiter

Les règles du projet (branches, PR, messages de commit) sont dans [CLAUDE.md](../CLAUDE.md). Les vérifications :

```bash
cargo fmt && cargo clippy --all-targets && cargo test
```

à la racine, puis, si le firmware a changé :

```bash
cd crates/firmware && cargo fmt && cargo clippy --all-targets
```
