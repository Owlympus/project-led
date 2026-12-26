# ADR-0018 : Alimentation par un bloc 12 V externe, pas de 230 V dans la lampe

- **Statut :** Accepté
- **Date :** 2026-12-07

## Contexte
Avant de dessiner un circuit imprimé pour remplacer la plaque d'essai, il fallait choisir comment la lampe est alimentée : directement en **230 V**, avec la conversion vers le 12 V dans la lampe, ou par une **alimentation externe**.

Une lampe avec un simple câble secteur fait plus « produit fini ». Mais le 230 V est dangereux (choc électrique, échauffement, incendie dans un tube fermé), et une alimentation secteur doit respecter des distances d'isolement et des normes (marquage CE, directive basse tension, compatibilité électromagnétique) qu'on ne peut pas vérifier soi-même. Les lampes pourront aussi aller chez d'autres utilisateurs.

## Décision
La lampe est alimentée par un **bloc 12 V externe, sur le cordon** (« alimentation en ligne »), déjà certifié. **Aucune partie en 230 V dans la lampe** : tout le circuit de la lampe reste en basse tension (12 V, 5 V, 3,3 V).

## Alternatives envisagées
- **Concevoir soi-même la conversion 230 V → 12 V** (alimentation à découpage dessinée composant par composant) : écarté, trop dangereux et impossible à faire certifier ; même un électronicien expérimenté achète un module tout fait pour un tel projet.
- **Module secteur certifié intégré** (ex. Mean Well IRM-30-12, encapsulé, sur une petite carte secteur séparée avec fusible et bornier) : possible et plus « haut de gamme », mais il ajoute du 230 V et de la chaleur (4 à 5 W) dans le tube, et demande des précautions de conception et d'essai. Écarté pour la v1 ; à reconsidérer plus tard si besoin.

## Conséquences
- Le circuit imprimé de la lampe (carte porteuse) n'a que de la basse tension : plus simple et sans danger à souder, tester et déboguer en USB.
- La lampe a une **prise d'entrée 12 V** à l'arrière, à côté de la prise USB-C de débogage. Une prise jack **5,5 × 2,1 mm**, le standard des blocs 12 V, **vissée dans le pied** et reliée à la carte par un bornier (précisé le 2026-12-26 : elle était d'abord soudée sur la carte).
- Le bloc se choisit d'après la consommation de la bande (1,5 m × 15 W/m = 22,5 W au maximum, consommation réelle encore à mesurer) : un bloc 12 V de **3 A (36 W)** garde ~40 % de marge. **Mise à jour (2026-12-26) :** pour les lampes de 2 m (ADR-0020), un bloc de **5 A** chacune.
- Sur la carte, côté entrée : protection contre l'inversion de polarité, fusible réarmable, et le condensateur de 1000 µF de la bande.
- Le driver LED 12 V 36 W actuel (230 V raccordé à son bornier) reste pour le banc d'essai ; la lampe finale prendra un bloc avec cordon et prise secteur.
