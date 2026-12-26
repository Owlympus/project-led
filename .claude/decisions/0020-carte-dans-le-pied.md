# ADR-0020 : Lampe debout de 2 m, avec la carte dans le pied

- **Statut :** Accepté
- **Date :** 2026-12-26

## Contexte
La taille du circuit imprimé (ADR-0019), la place de l'antenne et le côté des prises dépendent de l'endroit où se trouve la carte. Il fallait donc le choisir avant de reprendre le routage.

Contraintes : au moins 15 mm sans métal autour de l'antenne, prises jack et USB-C à l'arrière de la lampe (ADR-0018), une carte de 80 × 30 mm et d'environ 20 mm de haut (25 mm à prévoir en réalité, voir la fiche : le condensateur de 1000 µF en fait jusqu'à 21,5, plus l'épaisseur de la carte), et une bande de 15 W/m au maximum (annonce). La bande achetée mesure 5 m.

## Décision
La lampe est **debout** : un tube diffusant posé sur un **pied qui contient la carte**. Le tube ne contient que la bande et son support.

La partie lumineuse mesure **2 m**, sans compter le pied : 40 pixels. Les 5 m de bande donnent **deux lampes** (une carte et un bloc 12 V chacune), et le mètre restant sert de réserve pour remplacer des tronçons en panne (coupe tous les 5 cm).

Le pied est en deux parties : un **socle en acier**, qui fait le poids, et un **corps imprimé en 3D** par un service en ligne, qui loge la carte et tient le tube.

## Alternatives envisagées
- **Tout dans le tube** : une seule pièce, mais un tube plus gros (~50 mm), une zone sombre d'environ 10 cm, et la carte près de la chaleur et du métal éventuel de la bande.
- **Barre couchée, boîtier au bout** : carte à l'écart aussi, mais un bloc visible à une extrémité.

## Conséquences
- Le tube peut rester fin et éclairé sur toute sa longueur.
- Le pied est à dessiner ; la carte est surélevée pour que l'antenne reste à 15 mm au moins de l'acier. Wi-Fi à vérifier en vrai.
- La prise jack, vissée dans la partie imprimée du pied, et la prise USB-C de la carte sortent à l'arrière ; les fils de la bande montent dans le tube.
- La carte peut garder à peu près sa taille, raccourcie pour que l'antenne dépasse (voir la relecture dans `hardware/lamp-board/README.md`).
- Chaque lampe consomme jusqu'à **30 W** pour la bande, soit ~2,8 A en 12 V avec la carte. Un bloc de 3 A (prévu dans l'ADR-0018 pour 1,5 m) n'a presque plus de marge : prévoir un bloc de **12 V 5 A par lampe**, à confirmer après mesure.
- La carte est à revoir pour ce courant : fusible, prise jack, MOSFET d'entrée.
- Firmware : passer de 30 à 40 pixels, et agrandir la mémoire d'envoi (`DMA_TX_BYTES`, 1 024 octets pour une image de 1 040). **Fait (2026-12-26)** : `DMA_TX_BYTES` est maintenant calculé d'après le nombre de pixels.

**Pas encore décidé** (propositions à confirmer) :
- tube : ~40 mm de diamètre extérieur, opale ou satiné, d'une pièce ou en deux fois 1 m, après un essai de diffusion (les LED sont espacées de 16,7 mm) ;
- bande collée sur un plat en aluminium, pour la chaleur et la tenue ;
- socle : disque d'environ 25 cm de diamètre et 8 mm d'épaisseur, ~3 kg (estimation), à ajuster à l'essai ;
- corps : ~12 cm de diamètre et 6 cm de haut, en PETG ou en nylon (PA12) ; support de la bande vissé dans l'acier pour reprendre l'effort du tube ;
- emplacement du bouton tactile.
