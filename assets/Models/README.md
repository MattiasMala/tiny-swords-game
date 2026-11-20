# Modelli 3D di Tiny Swords

Ricostruzione 3D degli sprite del pacchetto, generata da script Blender (5.3). Ogni modello vive in
`<Gruppo>/<nome>/` con:

| file | uso |
|---|---|
| `build.py` | sorgente: costruisce il modello da zero (non modificare a mano i `.blend`) |
| `<Nome>[_<Colore>].glb` | **asset per il gioco** (Bevy, glTF binario) |
| `<Nome>[_<Colore>].blend` | scena Blender per ispezione/ritocchi (si apre in Material Preview) |
| `<Nome>[_<Colore>].png`, `_<vista>.png` | anteprime renderizzate |

Gli edifici con colore di squadra esistono nei 5 colori (`Blue`, `Black`, `Purple`, `Red`, `Yellow`).

| gruppo | contenuto |
|---|---|
| `Buildings/` | edifici principali (casa, caserma, castello, torre, tiro con l'arco, monastero), 5 colori |
| `ExtraBuildings/` | edifici extra; quelli con stendardi/tetti di squadra in 5 colori |
| `Props/` | decorazioni (barili, rovine, pozzo, mulino, …) |
| `Nature/` | alberi, ceppi, rocce, scogli |
| `Resources/` | oro, pietra, legno, carne, attrezzi |
| `FX/` | fogli di sprite 2D degli effetti |

**Restano 2D** (nessun modello, li disegna il gioco come sprite): unità/truppe, personaggi, animali
(pecore, paperella), piante piccole (fiori, erba, felci, trifoglio, canne, funghi, zucche, ninfee,
albero secco) e cespugli, nuvole.

## Rigenerare

```sh
"C:/Program Files/Blender Foundation/Blender 5.3/5.3/python/bin/python.exe" assets/Models/_lib/build_all.py            # tutto
"C:/Program Files/Blender Foundation/Blender 5.3/5.3/python/bin/python.exe" assets/Models/_lib/build_all.py Props/barrel  # uno solo
... build_all.py --no-render          # solo .glb/.blend e controllo budget, senza anteprime
```

`build_all.py` controlla ogni `.glb` contro i budget e riscrive `budget.md`.
`_lib/check_glb.py` renderizza un `.glb` esattamente come lo vede il gioco.

Carico macchina: i Blender in background girano a priorità sotto-normale con pochi thread
(`TSW_THREADS`), al massimo `TSW_RENDER_SLOTS` render GPU contemporanei su tutto il PC (default 2) e
`build_all.py` lancia 3 processi alla volta (`-j`). Molti render EEVEE in parallelo hanno fatto crashare
il driver: non alzare questi limiti.

## Il `.glb` per il gioco

- Unità: metri, Y in alto (convenzione glTF/Bevy). Il fronte del modello guarda verso +Z (verso una
  camera Bevy di default), l'origine è al centro della base, a terra.
- Una sola mesh (`body`) per modello; i pezzi che il gioco anima sono nodi separati `part_<nome>`
  con l'origine sul perno (es. le pale del mulino).
- Il contorno scuro è uno *inverted hull* già cotto nella mesh: **richiede il backface culling attivo**
  (i materiali sono esportati single-sided, Bevy lo rispetta di default; non forzare `double_sided`).
- I colori piatti e il contorno sono raccolti in un'unica texture palette (`Palette`); le altre
  texture sono pixel art con filtro *nearest*. Draw call per modello = materiali usati (vedi `budget.md`).
- I materiali sono opachi, roughness 1, metallic 0: la luce del gioco li illumina come gli sprite HD-2D.

## Effetti visivi: 2D, non modellati

Fuoco, fiammelle, luccichii dell'oro e fumo **non sono geometria**. Nel modello c'è solo un *socket*:
un nodo vuoto `FX_<nome>` con gli *extras* glTF che Bevy espone come `GltfExtras`:

```json
{"tsw_fx": "fire", "sprite": "FX/fire.png", "frames": 8, "fps": 10, "height_m": 0.9, "note": "..."}
```

Il gioco ci disegna il flipbook 2D (billboard rivolto alla camera, alpha mask, non illuminato) da
`FX/<tipo>.png` (strisce orizzontali di frame, generate da `FX/make_fx.py` con i colori del pacchetto).
Nei `.blend` e nelle anteprime c'è un cartoncino col frame 0 solo per riferimento: non viene esportato.

| tipo | dove | nota per il gioco |
|---|---|---|
| `fire` | falò, fuoco del campo, forgia | flipbook + luce puntiforme tremolante |
| `candle` | candela del santuario, lanterne | flipbook + piccola luce calda di notte |
| `sparkle` | oro (giacimenti, forziere) | luccichio a intervalli casuali, non continuo |
| `smoke` | comignoli | meglio un piccolo emettitore di particelle; il foglio è un ripiego |

Effetti che vanno fatti **nel gioco** e non hanno socket:

- **Evidenziazione al passaggio/selezione** (gli sprite `*_Highlight.png` dell'oro): contorno o tinta via
  shader/materiale sull'entità selezionata.
- **Oscillazione al vento** di alberi e bandiere: vertex shader (spostamento proporzionale
  all'altezza) o rotazione leggera del nodo; i modelli sono statici.
- **Schiuma dell'acqua** attorno agli scogli: già prevista sul piano dell'acqua (vedi `docs/ARCHITECTURE.md`).
- **Rotazione** delle pale del mulino, dell'ingranaggio di Siege e della sega: animare i nodi `part_<nome>`.
