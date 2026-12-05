# Giochi PC da un exe (bozza)

Stato: **approvata**; passi 1, 2, 3, 4 e 5 di §8 fatti (nel codice, non provati su dispositivo): il passo 1 nel core, nella FFI (`zl-core/src/pc_games/`, `zl-ffi`) e nell'app (`pcgames/`, `ui/pcgames/`, Impostazioni), il passo 2 è `PodHost.addPcGame` (API 5, contratto in `spec/pods.md` §8), il passo 3 (WinNative e Winlator, §3 e §4) è nel core, nella FFI e nell'app; il passo 4 (GameNative e GameHub Lite, §3.4 e §3.5) anche, e il passo 5 (Shizuku, §3.6); per DroidDeck valgono entrambe le vie di §3 (cartella pubblica scelta
dall'utente come principale, Shizuku come seconda); il file del gioco resta `.localgameid` (§4). Requisito nuovo da aggiungere alla
roadmap (area Lancio, accanto a RF-11).

Un gioco Windows portable (una cartella con un `.exe`) diventa un gioco della cartella "PC" senza
passi a mano: il launcher lo registra nel client PC scelto, prepara ciò che serve per lanciarlo e
scrive il file del gioco in `windows/`. Il lancio passa poi per i profili di `emulators.json`
come per ogni altro gioco.

## 1. Da dove si entra

La pipeline è una sola, nel core (`zl-core`, modulo `pc_games`), e ha due ingressi:

| Ingresso | Chi | Come |
| --- | --- | --- |
| "Aggiungi gioco" nella cartella "PC" | l'utente | selettore di file navigabile col pad, sceglie un `.exe` |
| `PodHost.addPcGame(PcGameAddRequest)` | un Pod con il permesso `pc_games.add` (per esempio uno che scarica giochi) | chiamata dell'API dei Pod 5, stessa chiamata del core (`Core.add_pc_game`) usata dal tasto; un solo codice per entrambi |

L'esito è sempre strutturato: `Added { game_id }` oppure un codice (§6). L'app lo traduce.

## 2. Il flusso

1. **Esame della cartella.** Si elencano gli `.exe` (radice e sottocartelle immediate). Si
   scartano gli installatori e i disinstallatori (`unins*`, `setup*`, `vc_redist*`, `dxsetup*`, più `vcredist*`, `dotnetfx*`,
`oalinst*`, `unitycrashhandler*`, `crashreporter*`, `crashhandler*`: elenco in `zl-config`). Un
exe scelto esplicitamente vale anche se il nome sembra un installatore. Gli exe senza
intestazione PE valida non sono candidati: se non ne resta nessuno l'esito è `not_pe`. Se resta un exe solo è quello; se ne restano più, l'utente sceglie
   (dalla UI) o vale quello passato dal Pod; se nessuno, errore `no_executable`. Dall'intestazione
   PE si legge se è a 32 o 64 bit (serve ad alcuni client).
2. **Titolo.** Quello dato, altrimenti il nome della cartella ripulito (come per le ROM).
3. **Client.** Quello per gioco se scelto, altrimenti il **predefinito delle impostazioni**
   (Impostazioni → PC → Client per i giochi non Steam). Si propongono solo i client installati
   che hanno una strategia (§3).
4. **Posizione.** Se il client vuole la cartella in un posto preciso (§3), la si sposta lì
   (rinomina sullo stesso volume, altrimenti copia verificata e poi cancellazione). Lo
   spostamento si chiede all'utente una volta, con l'opzione "copia invece di spostare".
5. **Registrazione** nel client con la sua strategia.
6. **File del gioco** in `windows/` della prima cartella giochi attiva (§4), poi rescan: il gioco
   compare in "PC".
7. **Metadati** con l'orchestratore che c'è già, per titolo (§5).

## 3. Le strategie dei client

Ogni client ha una strategia, scritta come dato accanto al suo emulatore in `emulators.json`
(campo nuovo `pc_import`), più il codice che la esegue nel core. Il lancio resta un profilo.

| Client | Strategia | Cosa fa il core | Profilo di lancio |
| --- | --- | --- | --- |
| DroidDeck | `scanned_folder` | mette la cartella nella memoria giochi che DroidDeck scansiona; nessun id | `VIEW` sull'exe: DroidDeck avvia il gioco della sua libreria che contiene quel file |
| GameNative | `scanned_folder_with_id` | mette la cartella in una `CustomGames` che GameNative scansiona (cartella delle impostazioni, §3.4) e scrive `.gamenative` con un id scelto da noi | `gamenative-custom-game`: `LAUNCH_GAME`, `game_source=CUSTOM_GAME`, `app_id`, `container_config` solo con più exe |
| WinNative | `boot_exe` | nessuna registrazione; serve un contenitore scelto dall'utente e la cartella sotto un'unità (§3.1) | `winnative-boot`: `container_id` + `boot_exe` (percorso Windows dell'exe) |
| Winlator cmod | `desktop_shortcut` | scrive un collegamento `.desktop` in una cartella pubblica (§3.2) | `winlator-shortcut`: `shortcut_path` + `container_id` |
| GameHub Lite | `manual_id` | non registra nulla: l'utente aggiunge il gioco in GameHub e incolla l'id che GameHub mostra (§3.5) | `gamehub-lite-local-2`: `LAUNCH_GAME` con `localGameId` |

Comportamento dei client, letto nei loro sorgenti pubblici (nessun codice preso):

- **DroidDeck.** Le sottocartelle immediate della sua memoria giochi diventano da sole giochi
  "aggiunti". Di serie quella memoria è la cartella dell'app su microSD/USB
  (`<volume>/Android/data/com.droiddeck.launcher/files/steam`), che un'altra app non può
  scrivere da Android 11 senza Shizuku. Due vie: (a) l'utente sceglie in DroidDeck una cartella
  pubblica come memoria giochi e indica la stessa cartella da noi; (b) con Shizuku (già usato da
  RF-81) si scrive nella cartella di serie (§3.6; Impostazioni la propone per ogni scheda di memoria o chiavetta USB). L'id del gioco lo calcola DroidDeck da un percorso
  interno, quindi non lo si conosce: per questo si lancia con `VIEW` sull'exe. Un exe che non è
  in libreria non parte: se DroidDeck non ha ancora scansionato, il primo lancio fallisce.
- **GameNative.** Una cartella in uno dei suoi `CustomGames` è un gioco; l'id sta nel file
  nascosto `.gamenative` (`{"appId": N}`) e se c'è viene usato. Al primo avvio GameNative
  **sposta** la cartella nella sua memoria interna (l'id resta). La build `modern` non ha
  l'accesso a tutti i file: forse non legge una cartella scritta da noi.
- **WinNative.** Lancia un exe dato col percorso Windows dentro un contenitore esistente, senza
  registrarlo. Unità di serie: `D:` = Download, `F:` = radice della memoria. La cartella del
  gioco deve stare sotto una di queste.
- **Winlator cmod.** Un collegamento `.desktop` letto da qualunque percorso; serve l'accesso a
  tutti i file e un contenitore esistente. Unità di serie: `D:` = Download.
- **GameHub Lite.** Nessun modo per un'altra app di aggiungere un gioco.

I contenitori (versione di Wine o Proton, DXVK, VKD3D) **non** li prepariamo noi nella prima
versione: stanno nei dati privati dei client. Per WinNative e Winlator l'utente sceglie una volta
il contenitore da usare (per gioco o predefinito, §3.3). DroidDeck e GameNative preparano il loro da soli.

### 3.1 Unità e percorso Windows

I client con contenitori vedono il telefono attraverso lettere di unità. Le unità di serie stanno
come dato in `pc_import.drives` (`letter`, `root`: cartella Android assoluta, senza `/` finale):
WinNative `D:` = Download pubblico e `F:` = radice della memoria; Winlator `D:` = Download
pubblico. Il percorso Windows di un exe si calcola **al lancio** (variabile `{pc_winpath}` del
pianificatore, `platforms.md`) dal tag `exe`: vince l'unità con la radice più lunga che contiene il
percorso, ogni cartella diventa un segmento (spazi e sottocartelle restano), `/sdcard` vale
`/storage/emulated/0`. Un percorso sotto nessuna unità, con `..` o con un `\` in un nome non si
mappa. Le unità sono quelle di serie: se l'utente le ha cambiate nel client, il lancio fallisce
(da provare).

Al momento dell'aggiunta la cartella deve stare sotto un'unità. Se già ci sta non si sposta
nulla (la cartella delle impostazioni non serve); se non ci sta si sposta (o copia) nella
**cartella dei giochi del client** (impostazione già esistente), che a sua volta deve stare sotto
un'unità. Senza cartella dei giochi, o con una fuori dalle unità, l'esito è `outside_drives` e
nulla viene spostato.

### 3.2 Il collegamento `.desktop` (Winlator)

`<Download>/Z-Launcher/shortcuts/<Titolo>.desktop` (costante `SHORTCUTS_SUBDIR` in `zl-config`,
sotto la radice della prima unità del client): una cartella pubblica che Winlator legge con
l'accesso a tutti i file, senza toccare i suoi dati privati. Contenuto:

```
[Desktop Entry]
Name=<titolo>
Exec=wine D:\\\\Giochi\\\\Foo\\\\foo.exe
Type=Application
StartupNotify=true
Icon=
StartupWMClass=foo.exe

[Extra Data]
container_id=<N>
```

Ogni `\` del percorso Windows si scrive come **quattro** `\` (Winlator ne toglie due volte: con
uno o due il percorso arriva a Wine senza separatori); il percorso segue l'ultimo `wine ` della
riga e non ha virgolette. Il file è il record della cartella dei collegamenti, non del gioco: il
suo percorso è nel tag `[pc_shortcut]` del file del gioco. Un collegamento con lo stesso nome e
contenuto diverso resta e il nuovo prende `(2)`; rimuovere il gioco non lo cancella (per ora).
Esempio esatto in `fixtures/pc_games/shortcuts/`.

### 3.3 Il contenitore

I numeri dei contenitori stanno nei dati privati del client: non si leggono, l'utente li scrive.
Impostazione `pc.container.<client>` (predefinito del client; Impostazioni, Libreria, Giochi PC,
riga "Contenitore di …") e, per gioco, la riga `[pc_container] N` del file del gioco, che alla
conferma di "Aggiungi gioco" parte dal predefinito ed è modificabile. Senza nessuno dei due
l'esito è `no_container`. Un file del gioco senza la riga usa al lancio il predefinito del client
(se c'è, altrimenti `missing_tag pc_container`). Il numero è un intero non negativo.

### 3.4 GameNative: cartella con id (`scanned_folder_with_id`)

La cartella del gioco deve essere una **sottocartella immediata** di una cartella che GameNative
scansiona per i giochi personalizzati. Quale lo sceglie l'utente (Impostazioni, Libreria, Giochi PC, "Cartella dei giochi di GameNative"; senza, `storage_not_set`). Il suggerimento mostrato è
`<memoria>/GameNative/CustomGames` (`GAMENATIVE_STORAGE_HINT` in `zl-config`): è solo un suggerimento, non si
crea né si presume nulla. Lo spostamento o la copia sono gli stessi di §2 (una cartella già lì non si tocca).

**L'id.** GameNative legge l'id del gioco dal file nascosto `.gamenative` nella cartella, JSON
`{"appId": N}` (accetta anche un intero nudo, scritto da versioni più vecchie). Lo scegliamo noi, dopo aver
collocato la cartella:

- se `.gamenative` c'è e contiene un intero positivo a 32 bit, **si riusa**, a meno che un'altra
  sottocartella della stessa cartella, o un altro gioco GameNative della nostra libreria (`pc_client`
  uguale e `localgameid`), abbia già quell'id: in quel caso se ne sceglie uno nuovo e si riscrive il file;
- se manca, o è **malformato** (non JSON, senza `appId`, non intero, zero, negativo, oltre `i32`), se ne
  sceglie uno e il file si **riscrive**: nessun codice di rifiuto (GameNative stesso lo rigenererebbe);
- il nuovo id parte da un hash FNV-1a a 32 bit del nome della cartella tagliato a 31 bit (positivo,
  mai 0), quindi è lo stesso per lo stesso nome; se è preso si prova il successivo (dopo `i32::MAX`
  si torna a 1). Gli id già presi sono quelli dei `.gamenative` delle altre sottocartelle e quelli dei
  giochi GameNative già in libreria (le loro cartelle GameNative può averle già spostate).
  Non si controlla l'id che GameNative darebbe da sé a una cartella senza `.gamenative` (hash del
  percorso): chi non ha il file non è un gioco nostro.

Un `.gamenative` che non si riesce a scrivere dà `storage_unreachable`.

**Il file del gioco** (§4): `[localgameid] N`, `[exe]`, `[pc_client] gamenative`, e `[pc_exe_rel]` (percorso
dell'exe scelto dentro la cartella, con `/`) **sempre**: il filtro degli exe di GameNative scarta meno del nostro
(solo `unins*`), quindi una cartella con un solo exe per noi può averne più d'uno per lui. Il lancio usa il
profilo `gamenative-custom-game`: `app_id` è `N` (intero), `game_source=CUSTOM_GAME` e `container_config` =
`{"executablePath":"<percorso relativo>"}` (stringa JSON, con l'escape fatto dal core: variabile
`{pc_container_config}`, `platforms.md`). Con un exe solo l'indicazione è superflua ma innocua (da provare, §9).

**La cartella si sposta.** Al primo avvio GameNative **sposta** la cartella nella sua memoria interna (l'id
resta, perché sta in `.gamenative`). Il nostro tag `exe` diventa quindi un percorso che non esiste più: il
lancio non lo usa per questo client (solo `localgameid` e `pc_exe_rel`). Il tag resta il record
di dove l'abbiamo messo e serve a `already_added`. Conseguenza: aggiungere di nuovo la stessa cartella
dopo lo spostamento dà `already_added`.

### 3.5 GameHub Lite: l'id si copia a mano (`manual_id`)

GameHub assegna l'id del gioco locale da sé e lo mostra solo nella schermata del gioco ("Local Game ID", con un
tasto di copia); da fuori non si può né leggere né scrivere né aggiungere un gioco. Quindi l'aggiunta
è in due chiamate, senza spostare nulla:

1. `PcGameRequest` senza `client_id`: il core esamina la cartella, sceglie l'exe (se sono più
   d'uno, `ambiguous_executable` prima), controlla `already_added`, e risponde **`needs_client_id`**
   con il percorso dell'exe da scegliere in GameHub. Nulla è stato spostato né scritto.
2. L'app mostra le istruzioni: aprire GameHub, "Add windows game", scegliere lo stesso exe, aprire la
   schermata del gioco e copiare il "Local Game ID"; un tasto apre GameHub (l'activity principale del
   pacchetto installato), un campo (con "Incolla") prende l'id. Poi richiama con `client_id`.

L'id si ripulisce dagli spazi ai lati; vuoto, con uno spazio o un carattere di controllo dentro, o oltre
`MAX_CLIENT_ID_CHARS` (128, `zl-config`) è **`bad_client_id`** (l'app lo mostra accanto al campo). Il
file del gioco ha `[localgameid] <id>`, `[exe]` (dove la cartella è già, nulla si sposta) e `[pc_client]
gamehub-lite`. Per questo client non c'è cartella dei giochi da impostare (`set_pc_storage` dà
`InvalidInput`); Impostazioni mostra solo una nota. L'id non si controlla contro GameHub: se è sbagliato
il lancio apre GameHub su un gioco che non c'è.

### 3.6 Cartelle private del client (Shizuku, facoltativo)

La cartella giochi di un client può stare in `Android/data` o `Android/obb` (il caso principale è quella di serie di
DroidDeck, §3). Da Android 11 un'app non ci scrive, e il core in Rust non può usare Shizuku: la divisione è questa.

1. **Il core decide.** Classifica la cartella giochi con la stessa regola dei salvataggi (due segmenti consecutivi
   `Android/data` o `Android/obb`, in qualunque maiuscola: `zl_saves::Tier`). Se è ristretta **e il core non riesce a
   scriverla da sé** (Android 10 e prima con l'accesso a tutti i file la aprono: allora tutto va come sempre), `add_pc_game`
   non sposta niente e risponde **`NeedsPlacement`**: il piano `PcPlacement` (client, titolo, cartella del gioco, cartella di
   destinazione `<memoria>/<nome>`, exe relativo, copia o spostamento). Solo i client `scanned_folder` (DroidDeck) hanno il
   piano; gli altri (GameNative scrive anche `.gamenative`, Winlator un collegamento) restano `storage_unreachable`.
2. **L'app esegue.** Con Shizuku pronto, il servizio di file di RF-81 (esteso, vedi sotto) mette la cartella nella
   destinazione: rinomina se il sistema lo permette (stesso volume), altrimenti copia verificata file per file e, per uno
   spostamento, cancella l'originale **solo dopo** la copia verificata; una copia fallita toglie ciò che ha lasciato.
   Tocca solo i due percorsi del piano.
3. **Il core chiude.** `finish_pc_placement(piano)` ricontrolla il piano con le impostazioni (client `scanned_folder`,
   destinazione sottocartella immediata della cartella giochi, che è ristretta; exe relativo senza `..`; altrimenti
   `InvalidInput`), rifiuta `already_added`, scrive il file del gioco in `windows/` (`[exe]` e `[pc_client]`, §4) e fa il
   rescan. Non guarda la cartella (non la può leggere).

L'app ha **una sola funzione** (`CoreProvider.addPcGame(richiesta, ascolto, ambiente)`) che fa le tre cose e non lascia mai
vedere `NeedsPlacement`: il tasto "Aggiungi gioco" e `PodHost.addPcGame` la usano entrambi, quindi anche i Pod ottengono
il posizionamento e gli stessi codici. Un fallimento è un rifiuto: `shizuku_not_installed`, `shizuku_not_running`,
`shizuku_no_permission` (Shizuku non pronto: nulla viene toccato), `storage_unreachable` (il servizio non parte o
Android rifiuta la cartella) o `move_failed` (destinazione già presente, sorgente sparita, copia non verificata,
originale non cancellabile). Il rifiuto `shizuku_no_permission` ha il tasto "Consenti Shizuku", gli altri due "Apri Shizuku"
(come nei salvataggi, `saves.md` §5).

**Il servizio.** `IFileService` ha sei chiamate in più (`placeBegin`, `placeRename`, `placeCopy`, `placeDeleteSource`,
`placeDeleteTarget`, `placeEnd`) e nessuna prende un percorso tranne `placeBegin(sorgente, destinazione)`: da lì in poi il
servizio può toccare solo quei due. `placeBegin` rifiuta (`INVALID`) percorsi non assoluti, con `.`, `..` o `/` doppi, una
sorgente dentro `Android/data` o `Android/obb` o con meno di tre cartelle, una destinazione fuori da quelle, una dentro
l'altra; una sorgente mancante è `NOT_FOUND`, una destinazione già presente `IO`. L'originale si cancella solo dopo una
copia verificata di quella sessione, la destinazione solo se la sessione ha iniziato una copia non finita. I collegamenti
simbolici fanno fallire la copia e non si seguono mai in cancellazione. La versione del servizio sale a 2.

**La cartella di serie.** `pc_import.default_storage` (percorso relativo alla radice del volume,
`Android/data/com.droiddeck.launcher/files/steam`) è un dato in `emulators.json`; il core costruisce il percorso per ogni
volume rimovibile (`pc_default_storages`). Impostazioni, Giochi PC: una riga per ogni scheda di memoria o chiavetta USB
montata (l'app ne elenca le radici, da Android 11 con `StorageManager`) che imposta la cartella giochi di DroidDeck su
quella; una riga di Shizuku mostra lo stato (pronto, non installato, non in esecuzione, senza permesso) con il tasto che
serve. Il percorso è quello della cartella dell'app di DroidDeck sul volume: è un fatto di comportamento letto dal suo
sorgente pubblico, nessun codice preso.

### 3.7 I giochi Steam installati nel client (DroidDeck)

DroidDeck ha una sua installazione di Steam: i giochi scaricati lì hanno il manifest di Steam
`steamapps/appmanifest_<id>.acf` nella sua cartella dell'app su ogni volume. Il launcher li porta in libreria senza
toccarli:

- **Il dato.** `pc_import.steam_library` in `emulators.json` è la cartella dei manifest, relativa alla radice del volume
  (`Android/data/com.droiddeck.launcher/files/steam/steamapps`). Il validatore la rifiuta (`bad_pc_steam_library`) se
  non è un percorso relativo semplice o se l'emulatore non ha un profilo per `steam`.
- **La lettura.** `zl_steam::manifest` legge il testo KeyValues di Valve (stringhe tra virgolette con `\"` e `\\`,
  blocchi `{}`, commenti `//`): `appid`, `name` (o `installdir` se manca) e il bit 4 di `StateFlags` (installato del
  tutto; 2 e 1024 sono un aggiornamento in coda o in corso e non tolgono il gioco). Un manifest senza id valido si salta.
- **Il core.** `import_client_games(client, volumi)` legge la cartella su ogni volume (memoria interna e schede) con
  l'accesso ai file dei salvataggi, cioè Shizuku dentro `Android/data`. Per ogni gioco installato non ancora in libreria
  scrive nella cartella `steam/` della prima cartella giochi attiva `<Titolo>.steamappid` con `[steamappid] <id>` e
  `[pc_client] <client>`, lo stesso scrittore dell'importazione con la Web API; poi fa il rescan. Un gioco è "già lì"
  se un file `.steamappid` con quell'id esiste ancora su disco (anche nascosto). Non cancella mai niente.
- **Il resoconto.** Installati, in download (non importati), aggiunti, già presenti; oppure un problema: `NoLibrary` (il
  client non ha la cartella nei dati), `Unreachable` (la cartella c'è ma non si legge: serve Shizuku), `NotFound`
  (nessun volume ha la cartella).
- **Il lancio.** Il tag `[pc_client]` sceglie il profilo `steam` di quel client anche se un altro client Steam è
  installato (`ResolvedBy::PcClient`); DroidDeck riceve l'id con `LAUNCH_GAME`.
- **L'app.** Impostazioni, Giochi PC: la riga "Importa i giochi installati in DroidDeck" per ogni client con
  `has_steam_library`; il sottotitolo mostra il resoconto o il problema tradotto.

## 4. Il file del gioco

`windows/<Titolo>.localgameid`, righe `[chiave] valore` come gli altri file tag:

```
[localgameid] 1234567
[exe] /storage/ABCD-1234/Games/Gioco/bin/Gioco.exe
[pc_client] gamenative
[pc_container] 2
[pc_shortcut] /storage/emulated/0/Download/Z-Launcher/shortcuts/Gioco.desktop
```

- `localgameid` c'è solo se il client ha un id (GameNative, GameHub): così Cocoon ed ES-DE lo
  leggono come oggi. È la prima riga. Le altre chiavi sono nostre; gli altri launcher le ignorano.
- Un `.localgameid` senza la riga `localgameid` ma con `exe` e `pc_client` è valido per lo
  scanner (`TagKind::PcExe` in `zl-tags`); con una sola delle due righe resta un file non valido.
- `exe` è il percorso Android; il percorso Windows (`D:\...`) lo calcola il core dalle unità del
  client al momento del lancio (§3.1), non si salva. `pc_container` c'è solo per i client con
  contenitori, `pc_shortcut` solo per `desktop_shortcut`, `pc_exe_rel` solo per GameNative, sempre (§3.4).
  Con `scanned_folder_with_id` il `exe` può diventare vecchio (il client sposta la cartella): il lancio
  non lo legge.
- I profili leggono le chiavi con `{tags.exe}`, `{tags.pc_container}` (RF-09); per consegnare un
  percorso come URI c'è `{tag_uri.exe}` (`file://` codificato).
- `pc_client` ha la precedenza sull'ordine della piattaforma al lancio (non sull'override del
  gioco): `by` = `pc_client`; il profilo è quello che `pc_import.profile` indica: `droiddeck-exe`
  (`VIEW`, dato = exe), `gamenative-custom-game`, `gamehub-lite-local-2`, `winnative-boot`,
  `winlator-shortcut`. Gli ultimi due hanno
  `pc_client_only`: non sono mai candidati per un gioco Windows qualsiasi (un client installato
  con un solo profilo "normale" continua a partire senza chiedere).
- Il file è l'unico record, come per `.localgameid` delle app (platforms.md): sopravvive a rescan,
  backup e reinstallazioni.

## 5. Metadati

Il titolo va all'orchestratore (RF-18) come per gli altri giochi `windows`. Se l'exe ha nelle
risorse un nome di prodotto si usa come secondo tentativo. L'icona dell'exe come ripiego per la
tile è per dopo.

## 6. Codici di errore

`no_executable`, `ambiguous_executable` (serve la scelta), `not_pe` (il file non è un exe
Windows), `client_missing`, `client_unsupported`, `storage_unreachable` (la cartella del client
non è scrivibile: si propone Shizuku o un'altra cartella; vale anche per il servizio di Shizuku che non parte, §3.6), `no_container` (WinNative e Winlator
senza contenitore né nella richiesta né nelle impostazioni), `move_failed`, `already_added` (stesso exe già in libreria),
`storage_not_set` (il client vuole una cartella di giochi e l'utente non l'ha indicata; aggiunto
nel passo 1), `outside_drives` (il client vede il gioco solo sotto le sue unità e né la cartella né
la cartella dei giochi ci stanno; passo 3, vale anche al lancio come codice `outside_drives` del
pianificatore), `needs_client_id` (il client dà ai giochi un id che l'utente legge nel client e la richiesta non
lo ha: nulla è stato spostato né scritto; porta l'exe da scegliere nel client; passo 4, §3.5) e `bad_client_id` (l'id
dato è vuoto, ha uno spazio dentro o è troppo lungo; passo 4). `client_missing` vale anche quando non c'è né un client dato né il predefinito;
`client_unsupported` per un client sconosciuto o senza `pc_import`.
Il passo 5 aggiunge tre codici dell'app, non del core (§3.6): `shizuku_not_installed`, `shizuku_not_running` e
`shizuku_no_permission`, quando la cartella giochi sta in `Android/data` e Shizuku non è pronto; `move_failed` e
`storage_unreachable` valgono anche per un posizionamento fallito. Sono costanti `PcGameCodes` dei Pod (aggiunte, API 5).

## 7. Dove sta il codice

| Parte | Dove |
| --- | --- |
| Esame della cartella, intestazione PE, strategie, file del gioco | `crates/zl-core` (`pc_games/`), con i tipi in un crate piccolo se crescono |
| Elenchi regolabili (exe da scartare, nomi delle unità di serie, suggerimento della cartella di GameNative, lunghezza massima dell'id) | `zl-config` |
| Strategia e unità di ogni client | `data/emulators.json` (`pc_import`) |
| Selettore dell'exe, impostazioni, scelta del contenitore | app (Compose) |
| `PodHost.addPcGame` | `pod-api`, nuova versione dell'API |
| Piano e chiusura del posizionamento in `Android/data` (`PcPlacement`, `finish_pc_placement`), cartelle di serie per volume | `crates/zl-core` (`pc_games/placement.rs`), `zl-ffi` |
| Scrittura con Shizuku (copia verificata, rinomina, cancellazione, solo sui due percorsi del piano) | app: `saves/PlacementSession.kt`, `saves/TreeFiles.kt` nel servizio di RF-81; `pcgames/PcPlacer.kt` |
| Casi di prova (cartelle con più exe, intestazioni PE, file del gioco attesi) | `fixtures/pc_games/` |
| Manifest di Steam (`appmanifest_<id>.acf`) | `crates/zl-steam` (`manifest.rs`), casi in `fixtures/steam_manifests/` |
| Giochi installati nel client (§3.7) | `crates/zl-core` (`client_library.rs`), `zl-ffi` (`import_client_games`), app `ui/settings/ClientLibraryRow.kt` |

## 8. Ordine

1. Core: esame della cartella e PE, file del gioco, strategia `scanned_folder` (DroidDeck), profilo
   `droiddeck-exe`; impostazione del client predefinito; "Aggiungi gioco" nella cartella "PC".
2. `PodHost.addPcGame` (fatto: API 5, permesso `pc_games.add`, codici in più `permission_denied` e `core_error`).
3. Strategie `boot_exe` (WinNative) e `desktop_shortcut` (Winlator), con la scelta del contenitore
   (fatto: unità come dato, `{pc_winpath}`, `pc.container.<client>` e `[pc_container]`, collegamento
   `.desktop`, profili `winnative-boot` e `winlator-shortcut` con `verified: false`; il contenitore
   di una chiamata di un Pod è sempre il predefinito del client).
4. `scanned_folder_with_id` (GameNative) e `manual_id` (GameHub)
   (fatto: `.gamenative` con id scelto da noi, `pc_exe_rel` e `container_config` (dalla fine del passo 5 sempre), id di GameHub in
   due chiamate con `needs_client_id` e `bad_client_id`, `client_id` nella richiesta del core e della FFI,
   schermata con le istruzioni, riga di GameNative nelle impostazioni con il suggerimento della cartella;
   `PodHost.addPcGame(richiesta, clientId)` per i Pod, `spec/pods.md` §8).
5. Shizuku per le cartelle private dei client
   (fatto: piano `NeedsPlacement` e `finish_pc_placement` nel core e nella FFI, servizio di file esteso con la sessione di
   posizionamento, una sola funzione dell'app per il tasto e per i Pod, codici `shizuku_*`, riga di Shizuku e cartelle di serie
   per volume in Impostazioni, `default_storage` come dato; GameNative scrive sempre `pc_exe_rel`).
6. Giochi Steam installati nel client, §3.7 (fatto e provato sul Thor: 16 giochi di DroidDeck su microSD letti con
   Shizuku, scritti con `[pc_client] droiddeck`; il lancio passa l'id a DroidDeck, che avvia l'exe del gioco).

## 9. Da provare sul dispositivo

- DroidDeck con Shizuku: il posizionamento nella cartella di serie `<volume>/Android/data/com.droiddeck.launcher/files/steam`
  riesce (rinomina sullo stesso volume, copia verificata su un altro, anche su microSD exFAT/FAT)? Il proprietario dei file
  creati da Shizuku è accettato da DroidDeck? Se la cartella `files/steam` non esiste ancora, crearla basta o DroidDeck
  deve prima averla creata? Poi DroidDeck la scansiona e il gioco parte con `VIEW`? Quanto dura la copia di un gioco da
  alcuni GB attraverso Binder e il servizio (il tasto resta bloccato su "Aggiungo il gioco")? Il permesso di Shizuku e il
  servizio sopravvivono a un riavvio di Shizuku?
- DroidDeck: scansiona una cartella pubblica scelta come memoria giochi? Quando (all'apertura, a
  ogni lancio)? `VIEW` su un exe con `file://` e con `content://` da un'altra app.
- GameNative build `modern` (senza accesso a tutti i file): legge una cartella scritta da noi in `GameNative/CustomGames`? E `legacy`?
- GameNative: il primo lancio funziona con una cartella appena aggiunta e `.gamenative` nostro (l'id è quello)? La cartella
  viene spostata nella sua memoria interna e l'id resta? `container_config` con `executablePath` vale anche al primissimo
  lancio, prima che il contenitore esista? `pc_exe_rel` e `container_config` ora ci sono sempre: GameNative li accetta
  anche per una cartella con un solo exe?
- GameHub Lite: `localGameId` (il "Local Game ID") parte con `autoStartGame` per un gioco aggiunto a mano? L'activity
  principale del pacchetto (`emuready.gamehub.lite` e `gamehub.lite`) si apre dal tasto della schermata?
- WinNative: `boot_exe` da un'app terza (componente esplicito, `new_task`); percorsi con spazi; unità `F:` per le cartelle fuori da Download.
- Winlator: `.desktop` fuori dalla cartella privata, percorsi con spazi (il percorso non ha virgolette), i quattro backslash per separatore, `container_id=` (il ramo `cmod_bionic` legge solo `=`), le unità cambiate dall'utente.
