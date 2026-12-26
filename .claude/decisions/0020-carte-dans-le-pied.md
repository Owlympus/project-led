# ADR-0020 : La carte se loge dans le pied de la lampe, pas dans le tube

- **Statut :** Accepté
- **Date :** 2026-12-26

## Contexte
La taille du circuit imprimé (ADR-0019), la place de l'antenne et le côté des prises dépendent de l'endroit où se trouve la carte. Il fallait donc le choisir avant de reprendre le routage.

Contraintes : au moins 15 mm sans métal autour de l'antenne, prises jack et USB-C à l'arrière de la lampe (ADR-0018), une carte de 80 × 30 mm et d'environ 20 mm de haut, et une bande qui peut dissiper jusqu'à 22,5 W sur 1,5 m.

## Décision
La lampe est **debout** : un tube diffusant posé sur un **pied qui contient la carte**. Le tube ne contient que la bande et son support.

## Alternatives envisagées
- **Tout dans le tube** : une seule pièce, mais un tube plus gros (~50 mm), une zone sombre d'environ 10 cm, et la carte près de la chaleur et du métal éventuel de la bande.
- **Barre couchée, boîtier au bout** : carte à l'écart aussi, mais un bloc visible à une extrémité.

## Conséquences
- Le tube peut rester fin et éclairé sur toute sa longueur.
- Le pied est à dessiner, à fabriquer et à **lester** ; le lest reste à 15 mm au moins de l'antenne.
- Les prises jack et USB-C sortent à l'arrière du pied ; les fils de la bande montent dans le tube.
- La carte peut garder à peu près sa taille, raccourcie pour que l'antenne dépasse (voir la relecture dans `hardware/lamp-board/README.md`).

**Pas encore décidé** (propositions à confirmer) :
- longueur de la lampe : multiple de 5 cm, la coupe de la bande ;
- tube : ~40 mm de diamètre extérieur, opale ou satiné, après un essai de diffusion (les LED sont espacées de 16,7 mm) ;
- bande collée sur un plat en aluminium, pour la chaleur et la tenue ;
- pied : ~20 cm de diamètre et ~2 kg de lest pour une lampe de 1,5 m, à ajuster à l'essai ; façon de le fabriquer ;
- emplacement du bouton tactile.
