# ADR-0019 : Circuit imprimé de la lampe, avec le module ESP32-C6 et l'abaisseur directement sur la carte

- **Statut :** Accepté (le choix des composants reste une proposition : voir `hardware/lamp-board/README.md`)
- **Date :** 2026-12-07

## Contexte
La lampe tourne sur une plaque d'essai : carte de développement Waveshare, module abaisseur LM2596, 74AHCT125 en DIP, fils volants. Pour une lampe finie, il faut un circuit imprimé, dessiné dans KiCad et fabriqué (par exemple chez JLCPCB). L'alimentation est un bloc 12 V externe (ADR-0018) : la carte est donc entièrement en basse tension.

Deux architectures étaient possibles : une **carte porteuse** qui reçoit une petite carte C6 toute faite (C6-Zero, XIAO), ou une carte avec **le module ESP32-C6 et toute l'électronique directement dessus**.

## Décision
Choix du propriétaire : **tout sur la carte**.
- Le **module ESP32-C6** (proposition : ESP32-C6-MINI-1, antenne intégrée) est soudé directement sur le circuit, avec sa prise **USB-C** (logs et flash par l'USB natif de la puce, accessible à l'arrière de la lampe) et ses boutons Boot / Reset.
- L'**abaisseur 12 V → 5 V** est dessiné sur la carte (un circuit intégré et ses quelques composants), plus de module tout fait. Un régulateur linéaire donne le 3,3 V de la puce.
- Le schéma est écrit directement au format **KiCad** (`.kicad_sch`), vérifié par le contrôle électrique de KiCad (ERC) ; le routage se fait dans KiCad.
- Les composants montés en surface sont posés par le fabricant (assemblage « PCBA ») ; les gros composants traversants (prise jack, bornier, gros condensateur) peuvent être soudés à la main.

## Alternatives envisagées
- **Carte porteuse avec une petite carte C6** : plus simple (tout se soude au fer, l'USB et l'antenne sont déjà réglés), mais plus encombrante et moins « produit fini ». Écartée par le propriétaire.
- **Garder des modules tout faits pour l'abaisseur** (LM2596, petit module 5 V) : rien à concevoir, mais encombrant (LM2596 : ~43 × 21 mm) et réglage au potentiomètre. Écarté.
- **Schéma en code (atopile)** : versionné et relu comme du code, mais un outil de plus à apprendre. Écarté au profit du fichier KiCad direct.

## Conséquences
- Plus compact, plus propre, et une seule carte à fabriquer par lampe.
- Plus délicat : la prise USB-C et les petits boîtiers ne se soudent pas au fer, d'où l'assemblage par le fabricant ; règles d'antenne (zone sans cuivre au bord de la carte) ; le premier essai a plus de chances de demander une deuxième version de la carte.
- Le firmware garde les mêmes broches (bande sur GPIO2, bouton sur GPIO3). Le module a **4 Mo** de flash au lieu de 8 : la table des partitions est à vérifier (firmware de 2,08 Mo en `--release`). **Mise à jour (2026-12-26) :** vérifié, le programme occupe 50 % de la place disponible avec la table par défaut d'`espflash`. En revanche, deux copies du programme (nécessaires à une mise à jour sans fil, non prévue) ne tiendraient pas : il manque ~48 Ko. Il faudrait alors réduire le firmware ou prendre la variante 8 Mo du module (ESP32-C6-MINI-1-H8).
- Il faut installer KiCad et la bibliothèque d'Espressif (symboles et empreintes des modules ESP32).
- Prochaines étapes : relire la fiche de conception, puis le schéma KiCad, le routage, ERC / DRC, la commande.
