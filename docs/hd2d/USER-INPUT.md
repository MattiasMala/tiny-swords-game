# Richiesta dell'utente (2026-11-19) — modelli 3D e illuminazione HD-2D

Testo dell'utente:

> Ok allora, implementiamo i modelli 3d, solo per le strutture e propos che non siano vegetazione, i singoli
> tronchi in 3d, le roccie in 3d, le strutture in 3d, come già detto vegetazione in 2d, personaggi in 2d, vfx in 2d
> sia che siano in giro sia che siano sopra o dentro le propos come per il campfire o per il baule [...]
> anche se quello che ha detto potrebbe non essere totalmente preciso da quello che ho capito adesso abbiamo
> ricopiato la pipeline che c'era in javascript, io voglio un sistema visivo illuminazione ombre ecc esattamente
> come lo fa octopath travelers II

I modelli sono in `assets/Models/` (libreria dell'utente, generata da script Blender: **non modificarla**;
leggere `assets/Models/README.md`, `budget.md`, `overview.png`). Gli alberi `Nature/tree*` NON vanno usati
(la vegetazione resta 2D).

## Lista dell'utente (forse incompleta)

**In 3D (mesh low-poly con texture pixel art)**
- Terreno e architettura naturale: l'isola a blocchi/chunk, le alture/terrazze, le pareti di roccia, le scale e i ponti.
- Tutti gli edifici dei 5 regni: Castello, Casa, Torre, Caserma, Arcieria, Scuderia, Fucina, Mercato, Monastero,
  Officina d'assedio, Deposito, Fattoria, Accampamento, Palizzata, Avamposto.
- Punti da conquistare e giacimenti: Miniera, Cava, Segheria, Ovile e i grandi massi/vene (boulder).
- Oggetti di scena solidi: forzieri chiusi e aperti, barili, casse, carri interi e rotti, tende, mulino, pozzo,
  pontili, relitti, rovine e muretti (ruin_arch, ruin_wall, column, statue, menhir, obelisk, grave, shrine),
  staccionate, cartelli, falò (pietre/legna 3D, fiamma 2D).
- Elementi naturali bassi e solidi: ceppi, tronchi caduti e cataste (fallen_log, logs, sticks), zucche, balle di
  fieno, alveari, ossa, cerchi di pietre.

**In 2D (billboard, a croce o decal piatti)**
- Tutte le unità e gli animali (billboard verticale): Pedone, Esploratore, Guerriero, Lanciere, Arciere, Cavaliere,
  Monaco, Ariete, Catapulta e Pecore.
- Alberi vivi e cespugli (billboard verticale) con animazione al vento e ombre sagomate (alpha-tested shadows).
- Vegetazione a terra con altezza (a croce / crossed quads): erba normale e alta, felci, canneti, funghi.
- Elementi rasoterra e superfici liquide (decal orizzontale): pozzanghere, ninfee, fiori bassi, trifogli/muschio,
  ciottoli piatti.
- Effetti e proiettili: fiamme di falò/torce, fumo, frecce, massi delle catapulte, particelle di cura e raccolta.

Nota: per zucche e pozzanghere/ciottoli la libreria ha (o non ha) modelli: `Props/puddle` e `Props/pebbles`
esistono come GLB ma l'utente li vuole piatti; le zucche non hanno un GLB e restano 2D.

## Report di Gemini incollato dall'utente (da verificare: «potrebbe non essere totalmente preciso»)

1. `Tonemapping::Linear` con `Hdr` taglia le luci sopra 1.0: usare TonyMcMapface o ACESFitted.
2. Luce ambientale e direzionale hanno lo stesso colore (`update_day`): il sole dovrebbe essere caldo e
   l'ambiente freddo (azzurro/indaco), così le facce in ombra sono complementari e danno volume.
3. `SHADE_GAIN = 1.35`, `shade = 0.3` → `keep ≈ 0.6`: quasi il 60% della luce è ambientale piatta. In Octopath
   il sole domina (75–80%). Inoltre il sole è alto (Y = 1.0): abbassarlo (0.55–0.75) per ombre più lunghe.
4. Le PointLight hanno `shadow_maps_enabled: false` e sono spostate verso la camera (`basis.toward * 0.4`):
   attraversano i muri. Abilitare le ombre sulle 4–6 più vicine e togliere l'offset.
5. Manca l'occlusione ambientale (SSAO) e una vera profondità di campo (DepthOfField) al posto delle due bande
   fisse di sfocatura in `light_post.wesl`.
