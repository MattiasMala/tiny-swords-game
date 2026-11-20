# Tiny Swords (Rust) — architettura

Riscrittura completa del gioco JavaScript in Rust: Bevy 0.20 + WebAssembly per il client, server nativo
autoritativo, simulazione in un crate puro condiviso. Le specifiche del vecchio gioco (regole, numeri, IA, UI)
sono in `docs/spec/*.md`; le note sulle API di Bevy 0.20 in `docs/bevy-0.20-notes.md`.

## Crate

| Crate | Ruolo | Dipendenze |
|---|---|---|
| `crates/sim` (`ts_sim`) | simulazione deterministica a tick fissi, generazione della mappa, IA, nebbia, stanza (lobby/sessioni/presa in carico dell'IA), protocollo di rete | solo `serde`, `postcard` |
| `crates/server` (`ts_server`) | server HTTP + WebSocket nativo (axum/tokio): file statici (`web/`, `assets/`, `fonts/`) e stanze di gioco. Ascolta di default su `0.0.0.0:8000` | `ts_sim` |
| `crates/client` (`ts_client`) | client Bevy (wasm32 nel browser, nativo per sviluppo): rendering HD-2D, input, UI, audio | `ts_sim`, `bevy` |

### Perché così

- **Server autoritativo**: la partita in rete non gira più nel browser dell'host. Chiudere o ricaricare una
  scheda non chiude la partita per nessuno. Ogni client ha un **token di sessione** (in `localStorage`): chi si
  ricollega con lo stesso token riprende il proprio regno, che nel frattempo era guidato dall'IA.
- **Stessa `Room` ovunque**: la logica di stanza (lobby, sessioni, tick, istantanee per giocatore) sta in
  `ts_sim::room` senza I/O. Il server la collega ai WebSocket; il client, in partita da solo, la fa girare in
  locale (nessuna latenza, funziona anche senza rete, modalità test F4). Il client parla sempre e solo il
  protocollo di `ts_sim::proto`, quindi c'è un unico percorso di codice per solo e rete.
- **La mappa non viaggia**: il generatore è deterministico; basta il seme. Viaggiano solo le modifiche
  (alberi abbattuti, giacimenti esauriti, edifici).

## Simulazione (`ts_sim`)

- Tick fisso a 20 Hz (`TICK_DT = 0.05 s`), `f32`, RNG proprio (PCG32) con seme per partita.
- Coordinate: `x` verso est, `y` verso sud, in pixel del vecchio gioco (una casella = 64). L'altezza è il livello
  intero della casella (0, 1, 2), più le scale.
- Entità in slab con id generazionali (`UnitId`, `BuildingId`, …), griglia spaziale per le query di vicinanza.
- Nebbia: `explored` e `visible` per fazione, aggiornate a 5 Hz.
- Le istantanee per giocatore contengono solo ciò che quel giocatore vede (niente "occhi" sui nemici).

## Rete

- `GET /ws` → WebSocket binario, messaggi `postcard` (`ts_sim::proto::{ClientMsg, ServerMsg}`).
- Il primo messaggio del client è `Hello { token, name }`. Il server risponde con la lobby, oppure, se il
  token appartiene a un regno di una partita in corso, con `Rejoin` + istantanea completa.
- Istantanee a 20 Hz: unità visibili ogni tick, edifici/giacimenti/memoria della nebbia solo quando cambiano.
- Se un giocatore si disconnette l’IA guida subito il suo regno; con lo stesso token lo riprende per tutta la partita.
  Se nessun giocatore è collegato la partita continua (guidata dall’IA) e viene chiusa dopo 5 minuti.

## Rendering HD-2D

Obiettivo: luci, ombre e post-produzione come in Octopath Traveler II. Il piano completo (con i criteri di
accettazione) è `docs/hd2d/PLAN.md`; il codice è in `crates/client/src/render/`.

- **Due build per il browser** (`build-web`): `web/pkg-webgpu/` e `web/pkg-webgl2/`. `web/index.html` sceglie
  WebGPU se il browser offre un adattatore hardware entro 5 s, altrimenti WebGL2; se la build WebGPU fallisce prima
  del primo fotogramma la pagina si ricarica una volta con `?gl=1`. Nel codice le differenze passano da un solo
  posto, `render/tier.rs`: livello **Full** (nativo e WebGPU) e **Compat** (WebGL2), con le capacità
  (`RenderCaps`: cascate d'ombra, luci, campioni del DoF, effetti con prepass). Il client nativo può simulare gli
  altri livelli con `--tier webgpu|compat`.
- **Terreno a blocchi** (stile Minecraft): colonne di blocchi per casella, mesh a chunk 32×32 con sole facce
  visibili e occlusione ambientale per vertice; texture prese dal tileset di Tiny Swords. Il mare è una mesh a
  blocchi 8×8 che salta quelli tutti di terra, con riflessi che fanno bloom, schiuma lungo la riva e anelli
  attorno agli scogli.
- **Modelli 3D** (`models*.rs`, `shaders/prop.wesl`) per edifici, oggetti di scena non vegetali, rocce, giacimenti,
  ceppi e risorse a terra: i `.glb` di `assets/Models/` (sola lettura) letti da un lettore GLB nostro, senza
  `bevy_gltf`. Al caricamento ogni modello diventa una sola mesh, le texture finiscono in un `texture_2d_array` per
  set di colori; si scaricano solo i modelli blu/neutri e gli altri quattro colori di squadra si ricolorano sulla
  CPU con `_lib/palettes.json`. Un materiale per set di colori, lo stato di ogni istanza (cantiere che sale,
  trasparenza a retino, sagoma di piazzamento verde/rossa, evidenziazione) sta nel `MeshTag`: Bevy le disegna in
  istanze. Se un modello non arriva o è rotto si torna al suo sprite, senza errori.
- **Restano 2D** (scelta dell'utente): unità, animali, tutta la vegetazione (gli alberi come sprite in piedi, erba
  e felci come quad incrociati, pozzanghere, ciottoli e fiori bassi come decalcomanie a terra) e **tutti gli
  effetti**, comprese fiamme e scintille sui modelli: i modelli hanno punti `FX_*` dove il gioco disegna un
  flipbook 2D. Gli sprite usano un materiale con ombre proprie (quad d'ombra rivolti verso il sole), una luce
  minima per restare leggibili e un pavimento di luce emissiva.
- **Luce** (`light.rs`, `light_keys.rs`, `hd2d.rs`): un sole (la luna di notte) sempre nella metà nord del cielo,
  così le ombre lunghe cadono in diagonale verso la telecamera; colore e altezza seguono nove chiavi del giorno
  (dall'alba alla notte, passando per l'ora d'oro e il tramonto). Al posto dell'ambiente di Bevy ogni
  materiale aggiunge un riempimento emisferico che dipende dal luogo (ombre oliva/marroni fra alberi e pareti,
  fredde in campo aperto e di notte), una luce frontale debole sui modelli e l'occlusione da contatto dei modelli
  (una mappa a terra). Fino a 48 luci puntiformi (24 su WebGL2) per fuochi, finestre, esplosioni, cure; su Full le
  due più vicine proiettano ombre.
- **Ombre**: 2 cascate (4096 nativo, 2048 WebGPU) con filtro gaussiano, 1 cascata su WebGL2. Su nativo anche SSAO
  e ombre di contatto (servono il prepass di profondità).
- **Post-produzione** (`post*.rs`, ordine fisso): profondità di campo tilt-shift nostra (fascia centrale nitida,
  sfocatura forte in basso e più leggera in alto, dischi di bokeh; su WebGL2 profondità analitica del terreno) →
  bloom → grading nostro (split toning per chiave, vignettatura, aberrazione cromatica ai bordi, raggi di sole in
  spazio schermo) → tonemapping ACES → FXAA. Barre, etichette e cornici di selezione sono disegnate da una seconda
  telecamera dopo la post-produzione, quindi restano nitide e nei loro colori.
- **Qualità**: il controllo del tempo per fotogramma abbassa il livello (2 tutto; 1 DoF a 12 campioni, niente
  ombre delle luci puntiformi, SSAO, aberrazione e pulviscolo; 0 senza luci né ombre, come prima).
- Strumenti: `--stats` stampa chiamate di disegno, triangoli e tempi; `cargo run -p ts-client --example
  shot_stats -- A.png [B.png]` misura luminosità, vignettatura e nitidezza di uno screenshot.

## Generazione della mappa

Pipeline deterministica orientata all'estetica (vedi `crates/sim/src/mapgen/`): forma dell'isola a bassa
risoluzione con contorni "a blocchi" come nel riferimento (`Reference/Map-example.png`), altipiani a terrazze
con pareti di roccia e scale, coste con scogli e isolotti, boschi a gruppi (abeti al centro, latifoglie gialle
e verdi ai bordi), cespugli ai piedi delle pareti, sassi, prati con pecore, sentieri di terra battuta fra i
castelli; poi le regole di gioco (castelli a ≥ 64 caselle, risorse di partenza, punti da conquistare, grandi
giacimenti, rovine e scorci).
