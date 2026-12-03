# Prestazioni (RF-91…93)

Contratto del Pod Prestazioni: cosa si misura, da dove arriva ogni valore, come si calcolano le
statistiche e come si conservano le serie. La raccolta (leggere file e comandi) è in Kotlin; il
**core Rust** (`crates/zl-perf`, `zl-db`, `zl-core`) interpreta i testi, deduplica i frame, calcola
e conserva. Le costanti regolabili sono in `zl-config/src/perf.rs`.

Idea di fondo, la stessa di SteamOS con gamescope e mangoapp: **i dati vengono dal sistema e dal
compositore (SurfaceFlinger), nessuna iniezione nel gioco.** Il gioco non sa di essere misurato.

## 1. Quando si registra

- Solo su richiesta. Due modi:
  - **Sempre per questo gioco**: scelta salvata nel database (`perf_games`); ogni avvio del gioco
    comincia una registrazione.
  - **Solo questa sessione**: l'app decide al volo (dall'overlay) e non salva niente sul gioco.
- Una registrazione è collegata alla sessione di gioco (`game_sessions`) per tempo, come le
  catture (`zl-captures`): la sessione dello stesso gioco più vicina, entro
  `SESSION_LINK_GRACE_SECS`. Il collegamento è facoltativo e si fa quando la sessione è chiusa.
- L'overlay dal vivo (RF-93) usa lo stesso percorso **senza registrare**: stesse letture, stessi
  calcoli, la curva degli ultimi minuti resta in memoria e non si scrive nulla.

## 2. Metriche e fonti

Ogni valore è **facoltativo e ha la sua fonte**. Un valore assente non è uno zero: non entra in
nessuna media, minimo o massimo, e il grafico lascia un vuoto. Unica eccezione di forma: la
frequenza dei core è una lista con un posto per core, e un core spento o illeggibile ha 0 MHz;
la frequenza media la calcola sui core con valore maggiore di zero.

| Metrica | Unità | Fonte | Senza Shizuku | Con Shizuku |
| --- | --- | --- | --- | --- |
| Corrente della batteria | mA, negativa in scarica | `BatteryManager` (`CURRENT_NOW`) | sì | sì |
| Tensione della batteria | mV | intent della batteria | sì | sì |
| Consumo | mW = abs(mA) × mV / 1000, calcolato dal core | le due sopra | sì | sì |
| Temperatura della batteria | °C | intent della batteria | sì | sì |
| RAM usata e totale | MB | `/proc/meminfo` (totale meno `MemAvailable`) | dove leggibile | sì |
| Frequenza dei core CPU | MHz per core | `cpufreq/scaling_cur_freq` | dove leggibile | sì |
| Margine termico | rapporto, 1,0 = soglia di limitazione | `PowerManager.getThermalHeadroom` | sì | sì |
| **FPS e tempi dei frame** | ms | `dumpsys SurfaceFlinger --latency <layer>` | **no** | sì |
| **Carico CPU** (totale e per core) | % | `/proc/stat` (differenza tra due letture) | **no** | sì |
| **Carico GPU** (Adreno) | % | `/sys/class/kgsl/kgsl-3d0/gpu_busy_percentage` o `gpubusy` | **no** | sì |
| **Frequenza GPU** | MHz | `kgsl-3d0/devfreq/cur_freq` (Hz) | **no** | sì |
| **Temperature CPU, GPU, scocca, batteria** | °C | `/sys/class/thermal/thermal_zone*` | dove leggibile | sì |

"Dove leggibile": molti file di `/sys` e `/proc` sono negati alle app normali; se la lettura
riesce il valore c'è, altrimenti manca. Il core non lo sa e non lo deve sapere: riceve il testo,
o niente.

I parser (`zl-perf`) prendono **testo**, non fanno I/O. Di ogni formato accettano le varianti note
e rifiutano il resto con un codice. Un campo che non si legge diventa assente; l'esito di ogni
lettura riporta i codici di ciò che è mancato (`issues`, §11).

### 2.1 Scelta del layer

`dumpsys SurfaceFlinger --list` elenca i layer, uno per riga. Per il gioco del pacchetto `P` si
considerano i layer il cui nome contiene `P` e si sceglie, in quest'ordine di preferenza:

1. `SurfaceView[P/...]` con `(BLAST)` (la superficie su cui disegna il gioco, percorso BLAST);
2. `SurfaceView[P/...]`;
3. un layer `P/...` della finestra dell'attività (ripiego: un gioco che disegna sulla finestra);
4. nient'altro: codice `layer_not_found`.

I layer di sfondo (`Background for`), `Task=`, `Bounds for`, `Dim Layer`, `ActivityRecord` non sono mai
scelti: non portano i frame del gioco. A parità di preferenza vince il primo nell'elenco. Il nome si
ripassa **intero** a `--latency`. Un cambio di layer durante la sessione (il gioco ricrea la
superficie) azzera la deduplica (§4).

## 3. Tempi dei frame: il testo di `--latency`

`dumpsys SurfaceFlinger --latency <layer>`:

- la **prima riga** è il periodo di refresh dello schermo, in ns (16666666 a 60 Hz);
- poi righe di **tre numeri** in ns, sull'orologio monotonico: ora desiderata di presentazione,
  ora di presentazione effettiva, ora in cui il frame era pronto.
- Una riga in cui un numero vale **0** è una posizione vuota dell'anello (mai scritta); una in cui
  un numero vale **9223372036854775807** (`i64::MAX`) è un frame **non ancora presentato**. Si
  ignorano entrambe (le seconde si contano a parte). Lo stesso per i numeri negativi.
- L'anello contiene **127 frame**: una lettura vede al più gli ultimi 127, e letture vicine si
  sovrappongono.

Il **tempo di un frame** è la differenza tra gli istanti di presentazione di due frame
consecutivi, in microsecondi (arrotondati). Una differenza oltre `MAX_FRAME_TIME_MS` è una pausa e
non un frame: non entra nelle statistiche e si conta come frame ignorato.

## 4. Deduplica tra letture successive

Il tracker (`FrameTracker`) tiene **l'ultimo istante di presentazione già contato** e il nome del
layer. A ogni lettura:

1. Ordina i frame validi per istante e toglie i duplicati esatti.
2. **Prima lettura** (o prima dopo un azzeramento): è solo la linea di base; si ricorda l'istante
   più recente e non si conta alcun frame (quelli visti sono precedenti all'inizio).
3. **Cambio di layer**: azzeramento come sopra (`layer_changed`).
4. **Salto indietro dell'orologio** (il frame più recente è più vecchio dell'ultimo contato):
   azzeramento (`clock_back`).
5. Altrimenti i frame **nuovi** sono quelli con istante maggiore dell'ultimo contato. Il primo
   ha come tempo la differenza con l'ultimo contato, così la catena dei tempi non ha buchi tra
   una lettura e l'altra; poi le differenze consecutive.
6. **Buco**: se nessun frame della lettura si sovrappone al già contato (il più vecchio è maggiore
   dell'ultimo contato) **e** l'anello era pieno (almeno 120 righe usate, cioè né vuote né tutte
   a zero), tra le due letture ne sono passati più di 127 e una parte è sparita: si segnala
   `frames_lost`. I frame presenti sono tutti nuovi, ma il tempo del primo non si calcola (la
   differenza con l'ultimo contato non è un frame). Non si stimano né si inventano frame.
   A 60 fps un buco compare con letture oltre i ~2 s; a 4 s non se ne perdono solo giochi sotto i
   30 fps: l'app lo sa dal codice e può scegliere un intervallo più corto.
7. **Nessun frame nuovo** (schermo fermo, gioco in pausa): la finestra non ha frame e gli FPS
   mancano; non sono zero.

Ogni finestra (un campione) porta: numero di frame, somma dei tempi, tempo massimo e tempo del
percentile 1% della finestra. Tutti i tempi confluiscono anche in un **istogramma** per la
sessione intera.

### 4.1 Gli ultimi frame, per il grafico dal vivo

Il tracker tiene anche un **anello degli ultimi `RECENT_FRAMES` tempi di frame singoli** (300), ciascuno
con il suo flag di scatto (§5.1), e il periodo di refresh dello schermo (prima riga di `--latency`,
in µs). L'anello si riempie con gli stessi frame che entrano nella finestra del campione, quindi
nessun frame compare due volte tra letture sovrapposte; si **svuota** al cambio di layer e al salto
indietro dell'orologio (il periodo di refresh resta: è dello schermo). Vive solo in memoria: non
entra nel blob né nel database. L'app lo legge con `perf_recent_frames(handle)`; con la vista osservata
il controller manda blocchi da una lettura, quindi l'anello si aggiorna a ogni intervallo, e poiché
`--latency` contiene fino a 127 frame, a 500 ms–1 s l'anello li riceve tutti.

## 5. Definizioni

- **FPS medio** = 1000 / (media dei tempi dei frame in ms). Non la media degli FPS: un frame lento
  pesa quanto dura.
- **Percentile dei tempi, "1% low" e "0.1% low"**: si ordinano gli N tempi **dal più lento**; con
  `p` in per mille (10 per l'1%, 1 per lo 0,1%) il rango è `k = max(1, ceil(N · p / 1000))`,
  calcolato con interi; il valore è il tempo al **rango k** (1 = il più lento). L'FPS è
  `1000 / tempo in ms`. Non è la media dei peggiori. Casi piccoli: con N ≤ 100 l'1% low è il frame
  più lento; con N ≤ 1000 lo 0,1% low è lo stesso frame. Con N = 0 il valore manca.
- **Min/max FPS**: tra gli FPS medi delle finestre che hanno frame. **Tempo medio e massimo**: del
  frame medio e del più lento della sessione.
- **Picchi**: massimo e minimo di ogni altra metrica, ignorando i campioni in cui è assente.
- **Medie** delle altre metriche: media aritmetica dei campioni in cui il valore c'è.
- **Per finestra**: gli stessi numeri su un campione solo; **per sessione**: sull'istogramma intero,
  che ha risoluzione di 1 µs e non perde nulla rispetto al tempo misurato, quindi i numeri sono
  esatti senza tenere ogni frame.
- **Scatto (hitch)**: vedi §5.1.
- **Confronto** tra due sessioni A e B: per ogni statistica la differenza `B − A` e, se `A ≠ 0`, la
  differenza in percentuale di A. Dove una statistica manca in una delle due, manca la
  differenza. Quale verso sia "meglio" (più FPS sì, più watt no) lo decide l'app, non il core.

### 5.1 Scatto

Un frame è **a scatto** quando dura **più del doppio della mediana dei 30 frame che lo precedono**
(`HITCH_FACTOR_PERCENT` = 200, `HITCH_MEDIAN_FRAMES` = 30) **e** almeno 25 ms (`HITCH_MIN_MS`).
La mediana segue un cambio di ritmo (un gioco che si assesta a 30 fps non ha scatti) e la soglia
minima impedisce che a 120 Hz pochi millisecondi in più passino per uno scatto. Finché non si
conoscono almeno `HITCH_MIN_HISTORY` = 8 frame non si giudica nulla. Il frame giudicato entra poi
nella finestra della mediana, che resta robusta (cinque scatti di fila non la spostano). Le pause
oltre `MAX_FRAME_TIME_MS` non sono frame e non sono scatti. Esempio: 59 frame a 16,6 ms e uno a 50 ms
danno 1 scatto; 200 frame a 40 ms ne danno 0.

Gli scatti si contano **per campione** (campo della finestra dei frame, nel blob dalla versione 2; un
blob versione 1 si legge con zero scatti), **per sessione** (somma dei campioni; colonna riassuntiva
`perf_runs.hitches`, migrazione 25, assente per le registrazioni senza frame e per quelle vecchie) e
**per punto del grafico** (`GraphPoint.hitches`, somma dei campioni raggruppati): così il grafico
della scheda evidenzia i campioni con scatti. Il confronto include gli scatti.

## 6. Intervalli

Scelte ammesse: **500, 1000, 2000, 4000 ms**, default 1000 (`zl-config`). Un valore diverso si
porta alla scelta valida più vicina (a parità, la più lenta).

### 6.1 Livelli di dettaglio

Come l'overlay prestazioni di SteamOS, quattro livelli, salvati dal core (`perf_level`, 1..4,
default 2, `set_perf_level` porta il valore nell'intervallo):

1. solo FPS;
2. FPS e grafico dei tempi dei frame;
3. in più CPU (carico, frequenza), GPU (carico, frequenza) e temperature;
4. tutto: in più batteria (corrente, consumo, temperatura), RAM, margine termico, 1% low e scatti.

Quali righe mostra ogni livello lo decide l'app (`PerfLevels`); un valore assente non diventa mai zero:
la riga mostra "—" con il motivo (per esempio "serve Shizuku").

## 7. Come arrivano i dati al core

Lavoro **a blocchi**: l'app legge, accumula le letture e le consegna al core in blocchi (fino a
`MAX_READINGS_PER_BLOCK`). Il core **non scrive nel database a ogni campione**: tiene la serie in
memoria e scrive solo

- a ogni **checkpoint** (`CHECKPOINT_SECS`, un solo `UPDATE` col blob compresso), così un'app
  uccisa perde al più un minuto;
- alla chiusura, con le statistiche.

Ciclo: avvia (riga creata, incompleta) → aggiungi blocchi → chiudi (statistiche, potatura, riga
completa). Una riga rimasta incompleta è una registrazione interrotta: si vede ed è cancellabile
come le altre. Una lettura grezza porta i **testi** letti (`--latency`, `/proc/stat`,
`/proc/meminfo`, file `cpufreq`, file `kgsl`, zone termiche) e i numeri già noti dalle API di
Android; il core li interpreta con i parser di §2 e restituisce la vista dal vivo.

## 8. Formato di storage

La tabella `perf_runs` (migrazione 24) ha una riga per registrazione: gioco, inizio e fine
(secondi Unix), intervallo, se Shizuku era attivo, sessione collegata (facoltativa), completa o no,
statistiche riassuntive (frame, FPS medio, 1% e 0,1% low, tempo massimo, consumo medio,
temperatura massima, carico medio di CPU e GPU) e il **blob** della serie. Le statistiche complete
si ricalcolano dal blob. `perf_games` tiene i giochi con "sempre". Cancellare un gioco cancella le
sue righe (`ON DELETE CASCADE`); cancellare una sessione scollega la registrazione.

Blob (`zl-perf`, versione 1): `ZLPF` · versione (1 byte) · lunghezza decompressa (u32 LE) · CRC-32
dei byte decompressi (u32 LE) · flusso zlib. Il CRC-32 si aggiunge all'Adler-32 di zlib, che qualche
modifica correlata dei byte lascia invariato. Dentro, interi a lunghezza variabile (LEB128, con zigzag per i segni):

- i contatori della sessione (buchi, frame ignorati) e il numero di campioni;
- per ogni campione: la differenza del tempo dal precedente, una maschera di presenza dei campi e,
  per ogni campo presente, la **differenza dall'ultimo valore presente dello stesso campo** (le
  liste, come le frequenze dei core, per posizione); la finestra dei frame (numero, somma dei
  tempi, massimo, percentile 1% della finestra);
- l'istogramma della sessione: coppie (tempo, quanti), in ordine di tempo con differenza dal
  precedente.

Un blob troncato, con firma o versione sconosciuta, manomesso (il controllo di zlib lo rileva), più
lungo del tetto o che si espande oltre `MAX_DECODED_BYTES` è un **errore con codice**
(`blob_truncated`, `blob_corrupt`, `blob_version`, `blob_too_large`): mai un panic né una serie a
metà. Il blob scritto non supera `MAX_BLOB_BYTES`; una registrazione di due ore con tutti i valori
resta molto sotto (test).

## 9. Conservazione e backup

- Si tengono le **ultime 20 registrazioni per gioco** (`KEEP_RUNS_PER_GAME`); alla chiusura di una
  nuova le più vecchie si cancellano.
- Una registrazione dura al massimo `MAX_RUN_SECS` e ha al massimo `MAX_SAMPLES_PER_RUN` campioni.
- **Le serie non entrano nel backup.** Il backup contiene il database intero (`VACUUM INTO`); nella
  copia `perf_runs` è svuotata e il file ricompattato. `perf_games` (la scelta "sempre") resta,
  perché è una preferenza e non una serie. Vedi `docs/spec/backup.md`.

## 10. Budget di costo

L'obiettivo è **meno dell'1% di FPS** sul gioco. Cosa lo garantisce:

- una sola lettura per intervallo (un `dumpsys` e pochi file piccoli), non un thread per metrica;
- il core lavora in memoria su blocchi: nessuna scrittura nel database per campione, un checkpoint
  al minuto, lavoro proporzionale ai frame della lettura;
- la sessione intera si tiene come istogramma, non come elenco di frame: memoria e blob non
  crescono con gli FPS;
- l'overlay dal vivo non registra: la curva sta in una finestra di memoria di dimensione fissa.

Da misurare sul dispositivo (non qui): costo reale di `dumpsys SurfaceFlinger --latency` e
confronto degli FPS con e senza registrazione.

## 11. Codici di esito

Ogni lettura restituisce, con la vista, i codici di ciò che è andato storto: `latency_invalid`,
`latency_empty`, `layer_changed`, `clock_back`, `frames_lost`, `frames_ignored`,
`proc_stat_invalid`, `meminfo_invalid`, `value_invalid`. Gli errori di una chiamata (registrazione
non trovata, blob illeggibile, tetto raggiunto) sono codici (`perf <codice>`). Il core non scrive
frasi: l'app le traduce (`strings.xml`).

## 12. La raccolta in Kotlin

Il core non legge niente: la raccolta sta nell'app (`android/app/.../perf/`), con la logica in classi
pure provate sulla JVM con fonti finte. I ritmi sono numeri di `zl-config`, consegnati dal core con
`perf_sampler_plan()` (blocchi, zone termiche, tentativi sul layer); l'intervallo scelto dall'utente
è salvato dal core (`perf_interval_ms`, `set_perf_interval_ms`).

### 12.1 Classi

- `PerfController` (uno per app): avvia e chiude le esecuzioni attorno alla sessione di gioco, tiene
  `mode` (`IDLE`, `LIVE`, `RECORDING`), `live` (l'ultimo `PerfLive`) e `privileged`. Le transizioni
  sono serializzate: una nuova esecuzione parte solo dopo la chiusura della precedente.
- `PerfSampler`: un giro di lettura per intervallo; `PerfBatcher` accumula e consegna il blocco;
  `LayerTracker` decide quando richiedere l'elenco dei layer.
- `ReadingSource` (`SystemReadingSource`): fonde le letture del dispositivo (`AndroidReadings`:
  batteria, margine termico, file leggibili) con quelle di Shizuku (`PrivilegedReadings`); ogni parte
  fallisce da sola e il testo di Shizuku vince.
- `PerfBackend` (`CorePerfBackend`): le chiamate al core, sostituibile nei test.
- `PerfForegroundService`: servizio `specialUse` con notifica, solo per la durata di una registrazione
  o vista dal vivo; se Android rifiuta l'avvio in primo piano il campionamento prosegue lo stesso.

### 12.2 Thread e costo

- Un solo thread dedicato (`zl-perf`), `THREAD_PRIORITY_BACKGROUND`; una lettura per intervallo, il
  tempo della lettura è tolto dall'attesa.
- Il core riceve **blocchi** (`SAMPLER_BLOCK_READINGS`, o al più dopo `SAMPLER_BLOCK_MAX_MS`). Con
  qualcuno che osserva `live` (overlay aperto) il blocco è di una lettura, così la vista segue ogni
  campione; il core in quel caso calcola solo in memoria, il database non si tocca.
- L'elenco dei layer (`--list`) è la chiamata più pesante: una volta all'avvio, di nuovo solo dopo
  `SAMPLER_LAYER_GONE_AFTER` letture di fila senza frame, e con attesa crescente (raddoppia fino a
  `SAMPLER_LAYER_RETRY_MAX`) finché il gioco non ha ancora un layer.

### 12.3 Servizio Shizuku

Un servizio utente **separato** da quello dei file dei salvataggi (`IPerfService`, classe
`PerfProbeService`, suffisso di processo `perf`), che resta vivo per la durata della registrazione e
viene fermato alla chiusura (`unbindUserService(..., remove = true)`: nessun processo inattivo tra una
partita e l'altra). Una sola chiamata AIDL (`sample(layer, maxZones)`) restituisce tutti i testi
grezzi, in un array di stringhe (`PerfWire`): latenza, `/proc/stat`, meminfo, kgsl, frequenze dei
core, zone termiche. Legge i file con `File.readText` (uid shell).

**SurfaceFlinger.** Prima strada, quella preferita: il binder. `ServiceManager.getService
("SurfaceFlinger")` per riflessione e `IBinder.dump(fd, args)` su una pipe, che è ciò che fa
`dumpsys`, senza avviare processi a ogni lettura (`BinderDumpRoute`). Ripiego: `dumpsys SurfaceFlinger
<args>` come comando (`ExecDumpRoute`). Una strada che fallisce una volta (risposta nulla o
eccezione) è scartata per tutta la vita del processo; un testo vuoto è una risposta valida e non fa
scattare il ripiego. `IPerfService.route()` dice quale ha risposto per ultima e l'app la scrive nel log
(`ZlPerf`) alla prima lettura: **da verificare su dispositivo** (il binder dipende dal permesso DUMP
della shell e dall'accesso all'API nascosta di `ServiceManager`; se non va, il ripiego funziona ma
costa un processo per lettura).

### 12.4 Avvio e fine

- Avvio: `AppViewModel.onGameStarted` chiama `PerfController.onGameStarted(gioco, pacchetto)`. Se il
  gioco ha "sempre" (`perf_games`) si registra; altrimenti, se gli overlay sono accesi e quello delle
  prestazioni (`builtin.perf:live`) è tra quelli attivi, parte la sola vista dal vivo (`record=false`);
  altrimenti non parte nulla. "Solo questa sessione": `recordThisSession()` (pulsante dell'overlay)
  sostituisce la vista dal vivo con una registrazione dello stesso gioco; `stopRecording()` la chiude.
- Fine: `AppViewModel.onResumed`, subito dopo la chiusura della sessione di gioco (`Recorded` o
  `Dropped`), chiama `onGameEnded()`: le letture ancora trattenute vanno al core, `perf_stop` salva e
  collega la registrazione alla sessione, il servizio in primo piano si ferma.
- Un blocco con `full=true` chiude l'esecuzione da solo.

### 12.5 Convenzioni di lettura

- Corrente: `BATTERY_PROPERTY_CURRENT_NOW` è in µA per documentazione, ma alcuni dispositivi rispondono
  in mA; sotto 10 000 in valore assoluto si prende per mA (`PerfMath.currentMa`). Il segno resta quello
  del dispositivo (alcuni lo invertono: da controllare sul Thor).
- Memoria: `/proc/meminfo` se leggibile, altrimenti un testo costruito da `ActivityManager.MemoryInfo`.
- Margine termico: `getThermalHeadroom(0)` (API 30+), `NaN` diventa assente.
- Senza Shizuku non si prova nemmeno a leggere `/proc/stat` e kgsl (negati); `/sys` termico e
  `cpufreq` si provano e se negati mancano.
- L'overlay dice, senza Shizuku, che FPS, carico GPU e carico CPU lo richiedono, con lo stato di
  Shizuku (non installato, non in esecuzione, senza permesso, pronto).

### 12.6 Che cosa manca

La misura del costo reale sul dispositivo (§10) e la prova su dispositivo di tutta la parte
grafica (§13).

## 13. L'HUD: overlay, secondo schermo e scheda del gioco

Stile SteamOS (gamescope e mangoapp), con l'aspetto del launcher: i colori vengono sempre dal tema
(`LocalZTheme`). I dati dei frame vengono dal compositore: **senza Shizuku non ci sono né FPS né
grafico**, e la UI lo dice (riga "serve Shizuku" e, sotto, lo stato di Shizuku e come attivarlo).

### 13.1 Il grafico dei tempi dei frame

`FrameTimeGraph` (Canvas) disegna `perf_recent_frames` (§4.1): la linea dei tempi dei frame (il più
nuovo a destra, un anello più corto lascia vuota la sinistra), una linea tratteggiata al periodo di
refresh dello schermo (16,7 ms a 60 Hz, 8,3 ms a 120 Hz; 16,7 finché una lettura non lo dà) e una
barra su ogni frame a scatto (§5.1). La scala verticale è sempre un multiplo intero del periodo
(2, 3, 4, 6 o 8 volte), il più piccolo che contiene il frame più lento con un margine del 15%: le linee
restano ferme mentre il gioco gira e un frame oltre il tetto (8 periodi) si taglia in cima. La
logica (`FrameTimeScale`) è pura e provata sulla JVM; se i frame superano le colonne ogni colonna
tiene il frame più lento del gruppo e il segno di scatto, così nessun picco si perde.

Costo: il grafico non ha stato né animazioni; si ridisegna solo quando arriva un nuovo anello, cioè a
ogni intervallo (500 ms–4 s), e alloca un solo percorso per disegno. Il controller chiede l'anello al
core (300 numeri) **solo** se qualcuno osserva la vista dal vivo **e** il livello disegna il grafico
(da 2 in su).

### 13.2 Dove si vede

- **Sopra il gioco** (schermo singolo, bolla e foglio): compatto = una riga (FPS e °C, come il
  livello 1); espanso = il livello scelto, piccolo (numero grande di FPS, grafico alto 72 dp, righe
  da 14 sp), più il pulsante del livello, l'interruttore "registra questo gioco ogni volta" e il
  pulsante per registrare o fermare la sessione. Si ridisegna una volta per intervallo.
- **Secondo schermo** (dashboard): scheda compatta e pagina espansa (un tocco, A) mostrano il
  livello scelto in forma fitta, che sta nello schermo anche al livello 4 con tutti i valori:
  grafico (44 dp) accanto agli FPS, righe da 13 sp su due colonne, un valore non leggibile è il solo
  trattino con una legenda. La pagina espansa mette i pulsanti in fila. Senza Shizuku il grafico non
  si disegna. L'host passa la superficie alle viste con `LocalOverlaySurface` (non cambia il
  contratto dei Pod).

### 13.3 Impostazioni e scheda del gioco

- Sezione "Prestazioni" nelle impostazioni dei Pod (`PodSlot.SettingsSection`, rotta `settings`):
  intervallo di misura e livello di dettaglio, salvati dal core. Lo stesso livello si cambia dal
  pulsante dell'overlay espanso (passa al successivo e riparte dal primo).
- Tab "Prestazioni" nella scheda del gioco (`PodSlot.GameTab`, RF-92): interruttore "registra ogni
  volta", elenco delle registrazioni (data, durata, FPS medio, 1% low, scatti; "interrotta" se
  incompleta; "nessun dato sui frame" se senza Shizuku), e per quella aperta il grafico degli FPS nel
  tempo e quello del frame più lento di ogni campione con i campioni a scatti segnati (fascia e punto),
  dalla serie salvata (`perf_run_series`). "Confronta con un'altra registrazione" mostra
  `perf_compare`: per ogni statistica i due valori, la variazione percentuale e "meglio" o "peggio"
  (più FPS è meglio, più ms o scatti è peggio: lo decide l'app, §5). Elimina con doppia pressione.
