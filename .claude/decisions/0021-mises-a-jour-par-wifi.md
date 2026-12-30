# ADR-0021 : Mises à jour par Wi-Fi, envoyées depuis le Mac

- **Statut :** Accepté (module de 8 Mo pour la carte finale : proposé, à confirmer)
- **Date :** 2026-12-30

## Contexte
Une fois la carte dans le pied, chaque nouvelle version du firmware demande de brancher un câble USB-C sur chaque lampe. On veut pouvoir l'envoyer par le Wi-Fi (*OTA*, « over the air »), sans risquer de bloquer une lampe.

## Décision
- **Deux emplacements pour le programme**, `ota_0` et `ota_1` : la lampe tourne sur l'un et reçoit la nouvelle version dans l'autre. Un envoi coupé ne touche pas à la version en service.
- **Table des partitions** à nous, `crates/firmware/partitions.csv`, pour 8 Mo de flash :

  | Partition | Adresse | Taille | Rôle |
  |---|---|---|---|
  | `nvs` | 0x9000 | 24 Ko | Données Matter (ADR-0011), **au même endroit qu'avant** |
  | `otadata` | 0xF000 | 8 Ko | Quel emplacement démarrer |
  | `ota_0` | 0x20000 | 4 032 Ko | Programme |
  | `ota_1` | 0x410000 | 4 032 Ko | Programme |

- **Le flash par USB** écrit toujours `ota_0` et efface `otadata` (réglage de `cargo run`). Sans cela, une lampe déjà mise à jour par Wi-Fi pourrait continuer à démarrer sur `ota_1`.
- **Le Mac envoie directement la mise à jour à la lampe**, par le réseau local.
- **La mise à jour est signée** : la lampe refuse un programme qui n'a pas été signé avec la clé du propriétaire, même s'il vient du réseau local. La clé secrète reste sur son Mac, hors du dépôt (public).
- **Retour en arrière par notre firmware** : une version qui ne démarre pas correctement rend la main à la précédente. Le programme de démarrage fourni par `espflash` gère les deux emplacements, mais a été compilé sans le retour automatique d'ESP-IDF.

## Protocole (étape 2, crate `ota`)
- Le Mac envoie d'abord une **offre signée** (version, taille, SHA-256 du programme), puis le programme par **blocs de 1 024 octets**, un à la fois. La lampe répond à chaque message ; sans réponse, le Mac renvoie le même. Après une coupure, l'envoi reprend où il en était, tant que la lampe n'a pas redémarré.
- **Signature ECDSA P-256** et SHA-256, avec les bibliothèques que Matter embarque déjà (`p256`, `sha2`, mêmes versions).
- La lampe refuse une version **qui n'est pas plus récente** que la sienne : sinon, quelqu'un pourrait lui renvoyer une ancienne mise à jour enregistrée sur le réseau. Pour revenir volontairement en arrière, on signe l'ancien programme avec un numéro plus grand.
- Chaque message tient dans un paquet **UDP**, port 42424.
- Le programme n'est pas chiffré. Quelqu'un sur le réseau local peut gêner un envoi, pas installer un programme.

## Dans la lampe et sur le Mac (étape 3)
- **Réseau** : le pilote Wi-Fi tout fait de `rs-matter-embassy` n'a que deux connexions UDP, déjà prises par Matter, et ne donne pas accès à sa pile réseau. La lampe a donc le sien (`matter/wifi.rs`), assemblé avec les mêmes briques publiques, qui fait tourner la réception à côté de Matter.
- **Flash** : une seule flash partagée (`flash.rs`), dont chacun ne voit que sa partition. La mise à jour efface secteur par secteur (4 Ko) au fil de l'envoi : la lampe s'arrête de courts instants, une ambiance peut donc saccader pendant l'envoi.
- **Numéro de version** : celui de `crates/firmware/Cargo.toml`, à augmenter avant chaque envoi. La commande le lit dans le programme compilé.
- **Clé** : créée par `updater key`. La partie secrète va dans `~/.config/project-led/update-key` (lisible seulement par le propriétaire, non chiffrée) ; la partie publique dans `crates/firmware/update-key.pub`, incluse dans le programme. Fichier vide : la lampe n'accepte aucune mise à jour.
- **Trouver les lampes** : le Mac envoie « qui est là ? » à tout le réseau local ; chaque lampe répond avec son numéro de série et sa version. Après l'envoi, la commande attend que la lampe annonce la nouvelle version.

## Retour en arrière (étape 4)
- Une version reçue par Wi-Fi est marquée « nouvelle » dans `otadata`, puis « à l'essai » à son premier démarrage. Elle est gardée après **20 s de suite sur le réseau** : elle peut alors au moins recevoir la mise à jour suivante.
- Si la lampe redémarre avant, quelle qu'en soit la raison, la version est marquée « invalide » : le programme de démarrage l'ignore et relance la précédente. Une coupure de courant pendant l'essai a donc le même effet ; il suffit de renvoyer la mise à jour.
- Le **chien de garde matériel** (RWDT) redémarre la puce si l'essai n'est pas réussi en 2 min : programme figé, ou Wi-Fi jamais rejoint.
- Un programme flashé par USB n'est pas mis à l'essai.

## Alternatives envisagées
- **Par l'app Maison** : Apple cherche les mises à jour dans le registre officiel de Matter, où notre lampe (identifiants de test) ne figure pas.
- **Par Matter, avec notre propre distributeur** : `rs-matter` a les deux côtés (*OTA Requestor* et *Provider*), mais le Mac devrait rejoindre la même *fabric* que la lampe. Trop de complications pour deux lampes.
- **Rester en 4 Mo** : deux copies n'y tiennent qu'en compilant pour la taille (`opt-level = "z"` : 1,98 Mo), avec ~50 Ko de libre par emplacement, avant même d'ajouter la réception.
- **Compiler notre programme de démarrage avec ESP-IDF** pour avoir le retour automatique : plus sûr si le programme plante dès ses premières instructions, mais une grosse chaîne d'outils en plus. À reconsidérer si le retour par le firmware ne suffit pas.

## Conséquences
- La **carte finale** a besoin de 8 Mo : proposition, remplacer l'ESP32-C6-MINI-1-N4 par l'**ESP32-C6-MINI-1-H8** (mêmes dimensions, même fiche technique). Prix, stock et pose par le fabricant à vérifier. Sur une carte de 4 Mo, cette table ne convient pas.
- Passer à cette table demande **un flash par USB**. L'appairage est conservé (vérifié sur la carte, 2026-12-30).
- Une panne avant que notre code de retour ne tourne (ou dans ce code) se répare par la prise USB-C.
- L'essai ne protège que les mises à jour **reçues par** un firmware 0.3.0 ou plus : c'est la version en service qui marque la nouvelle « à l'essai ».
- `matter/wifi.rs` reprend une partie du pilote Wi-Fi de `rs-matter-embassy` : à comparer avec l'original à chaque mise à jour de cette bibliothèque.
- **Perdre la clé secrète** oblige à en créer une autre et à reflasher chaque lampe par USB.

## Étapes
1. Table des partitions et emplacement affiché au démarrage.
2. Protocole d'envoi et signature, testables sur le Mac.
3. Réception dans la lampe et commande d'envoi sur le Mac.
4. Retour à la version précédente si la nouvelle ne démarre pas.
