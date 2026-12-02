# Overlay durante il gioco

Specifica degli overlay (RF-86…93): pannelli che i Pod mostrano mentre un gioco è in primo piano.
Il launcher fornisce il meccanismo; il contenuto viene dai Pod, integrati o esterni.

## 1. Obiettivi

- Un Pod dichiara **cosa** mostra durante il gioco. **Dove** e **come** lo decide il launcher.
- Lo stesso Pod funziona su schermo singolo e su doppio schermo, senza codice diverso.
- Chi ha due schermi usa il secondo come dashboard e non copre mai il gioco.
- Nessun servizio in primo piano mentre si gioca, salvo una funzione chiesta esplicitamente
  dall'utente (registrazione dello schermo, registrazione delle prestazioni) e solo per la sua
  durata.

## 2. Vincoli di Android

| Vincolo | Conseguenza |
| --- | --- |
| Mentre il gioco è in primo piano, i tasti del pad vanno al gioco | Il launcher non vede una scorciatoia del pad, salvo con un servizio di accessibilità (§5) |
| Sul doppio schermo un'attività del launcher può restare sul display libero | La dashboard non chiede permessi; riceve tocco e, quando ha il focus, il pad |
| Disegnare sopra un'altra app richiede "mostra sopra altre app" | Lo schermo singolo usa la bolla solo dopo che l'utente ha dato il permesso |
| FPS e carico GPU di un'altra app si leggono solo con i permessi della shell | Attraverso Shizuku, opzionale; senza, quei valori mancano e lo si dice |
| La cattura dello schermo chiede il consenso a ogni sessione e un servizio in primo piano | Solo quando l'utente avvia una cattura |

## 3. Concetti

- **Overlay**: ciò che un Pod dichiara con lo slot `PodSlot.Overlay` (API 4 del contratto). Ha
  un id, un'etichetta, una vista **compatta** (una riga o una piccola tessera: FPS e temperatura,
  ultima cattura) e una vista **espansa** (il pannello completo). Il Pod disegna con i componenti
  di `pod-ui` e il tema del launcher; non conosce la superficie.
- **Superficie** (`OverlaySurface`): dove l'host disegna gli overlay.
  - `SecondScreenSurface`: il display libero sul doppio schermo. Mostra la dashboard: le viste
    compatte di tutti gli overlay attivi in una colonna o griglia; A o un tocco apre la vista
    espansa.
  - `FloatingSurface`: sullo schermo singolo, una bolla piccola sul bordo; toccata, o aperta da
    una scorciatoia, diventa un foglio sopra il gioco con le viste compatte e, sotto, quella
    espansa scelta.
  - `InGameSurface` (dopo, fuori da questa fase): un HUD minimo dentro l'area del gioco.
- **Host** (`OverlayHost`, Kotlin): conosce le superfici disponibili, sceglie quella giusta in base
  alla modalità schermi, tiene l'ordine e la visibilità degli overlay (impostazioni dell'utente),
  gestisce focus e input, apre e chiude.
- **Apertura** (`OverlayTrigger`): tocco sul secondo schermo; riquadro nella tendina rapida di
  Android; tocco sulla bolla; scorciatoia del pad attraverso il servizio di accessibilità (§5).
- **Eventi di sessione** (RF-89): `GameStarted(game, emulator, display)` e `GameEnded(game,
  durata)`. L'host mostra la dashboard o la bolla a `GameStarted` e la ritira a `GameEnded`.

## 4. Doppio schermo

- A `GameStarted` sul display principale, il display libero passa dalla schermata attuale (hero o
  Now Playing) alla dashboard, se l'utente ha almeno un overlay attivo; altrimenti resta Now
  Playing.
- Il pad resta del gioco. La dashboard si usa col tocco; una scorciatoia (§5) le passa il focus e
  B lo restituisce al gioco.
- Un gioco che usa entrambi gli schermi (DS, 3DS, Wii U con GamePad) occupa anche il display
  libero: la dashboard non si mostra e si ripiega sulla bolla dello schermo singolo. Il caso va
  rivisto quando lo si affronta.

## 5. Scorciatoia del pad (opzionale)

- Un servizio di accessibilità del launcher, spento di default, attivato dall'utente dalle
  impostazioni con una spiegazione di cosa legge: solo gli eventi del pad, solo per riconoscere la
  combinazione, senza conservarli.
- Combinazione in `zl-config` (`OVERLAY_COMBO`, default Select + R3) tenuta per
  `OVERLAY_COMBO_HOLD_MS`, per non confondersi con il gioco. La scelta della combinazione dalle
  impostazioni non c'è ancora.
- Riconosciuta: apre la bolla o passa il focus alla dashboard. Gli altri eventi passano al gioco
  intatti.

## 6. Pod Registrazioni (RF-66, RF-90)

- **Raccolta**: legge `Pictures/Screenshots`, `DCIM/Screenshots` e `Movies` (cartelle in
  configurazione) e assegna ogni file al gioco la cui sessione contiene l'ora del file. Fuori da
  ogni sessione: "senza gioco". Lo spostamento a mano su un altro gioco vince sull'abbinamento.
- **Catalogo** nel core (`zl-captures`): file, tipo, ora, gioco, origine (sistema o launcher),
  preferito. Nessuna copia dei file; il catalogo segue i file che spariscono.
- **Cattura dal launcher**: dall'overlay, screenshot o avvio e fine della registrazione, con
  l'audio del gioco dove Android lo permette. Il file nasce già assegnato al gioco in corso.
- **Galleria**: per gioco, console o data; filtri per tipo e preferiti; anteprima e video col
  pad; tab nella scheda del gioco; uno screenshot come hero o sfondo del gioco.

## 7. Pod Prestazioni (RF-91…93)

- **Registrazione solo su richiesta**, per un gioco ("registra sempre questo gioco") o per la
  sessione in corso dall'overlay.
- **Campioni** a intervallo fisso (500, 1000, 2000 o 4000 ms, in `zl-config`). Senza Shizuku:
  batteria (corrente, tensione, consumo, temperatura), RAM, frequenze CPU e margine termico di
  Android, dove leggibili. Con Shizuku in più FPS e tempi dei frame (SurfaceFlinger), carico CPU,
  carico e frequenza GPU, temperature da `/sys`. Ogni valore ha la sua fonte; uno assente non è
  uno zero. Dettagli e definizioni in `docs/spec/perf.md`.
- **Raccolta** in Kotlin (API di Android, `/sys`, Shizuku) dietro un'interfaccia; **interpretazione
  dei testi, calcoli e memoria** nel core (`zl-perf`): deduplica dei frame, serie compresse per
  sessione (ultime 20 per gioco, fuori dal backup), media, 1% e 0,1% low, picchi, confronto.
- **Overlay**: quattro livelli come SteamOS (solo FPS; FPS e grafico dei tempi dei frame; in più CPU,
  GPU e temperature; tutto), scelti dall'overlay o dalle impostazioni e salvati dal core. Sulla
  bolla il compatto è una riga (FPS e temperatura) e l'espanso il livello scelto in piccolo; sul
  secondo schermo la dashboard mostra il livello scelto, a tutta superficie nella pagina espansa
  (`LocalOverlaySurface` dice alla vista dove è disegnata). Il grafico dei tempi dei frame evidenzia
  gli scatti. **Scheda del gioco**: elenco delle registrazioni, grafico nel tempo con gli scatti e
  confronto. Dettagli in `docs/spec/perf.md` §13.

## 8. Struttura del codice

| Parte | Dove | Responsabilità |
| --- | --- | --- |
| Contratto | `pod-api` | `PodSlot.Overlay`, viste compatta ed espansa, eventi di sessione; versione 4 |
| Host e superfici | app, `overlay/` | `OverlayHost`, `OverlaySurface` e le sue implementazioni, `OverlayTrigger` |
| Accessibilità | app, `overlay/trigger/` | il servizio opzionale della scorciatoia, isolato |
| Catalogo catture | `crates/zl-captures` | abbinamento alle sessioni, filtri, spostamenti; nessuna API Android |
| Cattura | app, `captures/` | MediaProjection e servizio in primo piano durante la cattura |
| Serie prestazioni | `crates/zl-perf` | campioni, compressione, statistiche; nessuna API Android |
| Raccolta metriche | app, `perf/` | `MetricsSource` per fonte (sistema, `/sys`, Shizuku) |
| Pod | `pods/builtin/captures`, `pods/builtin/perf` | usano solo il contratto e i servizi esposti |
| Costanti | `zl-config`: `overlay.rs`, `captures.rs`, `perf.rs` | ogni valore regolabile, commentato |

Regole: i crate del core non dipendono uno dall'altro senza motivo; il Kotlin parla col core solo
attraverso la FFI; un Pod non tocca l'host né le superfici; niente codice morto, niente costanti
fuori posto.

## 9. Ordine di lavoro

1. Contratto API 4, eventi di sessione, `OverlayHost` con `SecondScreenSurface` e `FloatingSurface`,
   riquadro nella tendina rapida.
2. Pod Registrazioni: raccolta e galleria; poi la cattura dal launcher.
3. Pod Prestazioni: raccolta senza Shizuku, poi con Shizuku; curva nella scheda; overlay.
4. Scorciatoia del pad con l'accessibilità.
