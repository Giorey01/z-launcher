# Salvataggi (RF-33, RF-57…60, RF-81)

Il **Pod Salvataggi** (`builtin.saves`) è integrato e usa lo stesso contratto dei Pod esterni
(`docs/spec/pods.md`): un tab nella scheda del gioco (`game_tab`), una voce nel menu Start (la
Vault) e l'evento `GameEnded`. La logica sta nel crate `zl-saves` e in `zl-core`; Kotlin tiene
solo l'accesso ai file che Android impone (permesso, Shizuku) e le schermate. Il core manda
**codici**, mai frasi: i testi stanno in `strings.xml` (italiano e inglese).

Ogni regola ha almeno un caso nei test di `zl-saves` o di `zl-platforms`; i casi condivisi con
Kotlin stanno in `fixtures/saves/`.

## 1. Modello dei dati

| Termine | Significato |
| --- | --- |
| Posizione | Un luogo dove un emulatore tiene salvataggi: cartella, schemi dei file, tipo |
| Per gioco (`per_game`) | I file di una posizione che appartengono a un solo gioco, riconosciuti dal suo nome o dal suo id |
| Condivisa (`shared`) | Un blocco che non è di un solo gioco: una memory card, una cartella con tutti i salvataggi dell'emulatore |
| Ambito (scope) | Ciò che si versiona: una posizione per gioco **per quel gioco**, oppure una posizione condivisa **intera** |
| Snapshot | Una versione di un ambito: l'elenco dei suoi file con dimensione e SHA-256, più il momento e il motivo |
| Blob | Il contenuto di un file, salvato una volta sola col suo SHA-256 come nome |

Un ambito è identificato da `(emulatore, posizione, gioco)`; per le posizioni condivise il gioco
manca. Gli snapshot di un ambito sono una sequenza ordinata per tempo.

## 2. Dove stanno i salvataggi: i dati (RF-57, RF-07)

Il campo `saves` di un emulatore in `data/emulators.json` (stesso file, stessa regola di
aggiornamento senza nuovo APK: vince la copia con `version` più alta). Il formato non cambia
`schema`: un'app più vecchia ignora il campo. La fonte dei dati è `scripts/saves_data.py`.

```json
"saves": {
  "bases": ["{storage}/RetroArch", "{app_data}/files"],
  "verified": true,
  "note": "testo libero",
  "locations": [
    { "id": "saves", "kind": "per_game", "label": "Saves", "dir": "saves",
      "include": ["**/{stem}.srm"], "exclude": [], "platforms": [] }
  ]
}
```

- `bases`: cartelle candidate in ordine; **vince la prima che esiste**. Una cartella scelta
  dall'utente per quell'emulatore (§4) prende il posto di tutte.
- `inherit`: l'id di un altro emulatore di cui questo (un fork) usa i dati; non si scrive altro.
  Le variabili `{package}` e `{app_data}` sono comunque quelle del pacchetto installato del fork.
- `verified`: un dispositivo vero ha confermato le cartelle. `note`: cosa può dover cambiare l'utente.
- Posizione: `id` (unico nell'emulatore, senza `/`), `kind`, `label` (inglese, l'app traduce),
  `dir` (cartella sotto la base, vuota = la base), `include` (schemi dei file relativi a `dir`;
  vuoto = tutto ciò che sta sotto), `exclude`, `platforms` (le console i cui giochi la usano;
  vuoto = tutte quelle dell'emulatore).

**Variabili.** Nelle basi: `{storage}` (la radice dell'archivio condiviso, di solito
`/storage/emulated/0`), `{app_data}` (`{storage}/Android/data/<pacchetto>`), `{package}`. In `dir`,
`include`, `exclude`: `{stem}` (nome del file del gioco senza l'ultima estensione), `{title_id}`
(l'id con cui l'emulatore conosce il gioco: l'id Switch tra parentesi quadre nel nome, l'id del disco
letto dal file; assente se non si conosce), `{platform}`. Una variabile sconosciuta è un errore
**al caricamento** del database (`unknown_save_variable`); un valore che manca per un gioco (nessun
`{title_id}`) rende la posizione **non applicabile** a quel gioco, mai uno schema vuoto.

**Schemi.** `*` = qualunque testo dentro un segmento, `?` = un carattere, `**` come segmento =
zero o più cartelle. Il confronto ignora maiuscole e minuscole (ASCII: gli archivi FAT e exFAT non
le distinguono). Il valore di una variabile entra come **testo letterale**: un titolo con `*` o `[`
non diventa uno schema.

**Regole del caricamento** (codici in `zl-platforms`): una posizione `per_game` deve usare
`{stem}` o `{title_id}` (`per_game_without_game_variable`), una `shared` no
(`shared_with_game_variable`); percorsi relativi, senza `..`, `\`, segmenti vuoti
(`unsafe_save_path`); parentesi graffe bilanciate (`bad_save_template`); id unici e piattaforme
esistenti (`bad_or_duplicate_save_location`, `unknown_platform`); `inherit` solo verso un emulatore
con dati propri (`bad_save_inherit`); almeno una posizione (`no_save_locations`).

## 3. Cosa trova il core per un gioco

1. Gli emulatori installati (i pacchetti li passa l'app) che hanno `saves`, in ordine del database.
2. Per ciascuno, la **base** (§4). Se non si raggiunge, l'emulatore è "non raggiungibile" (§5).
3. Le posizioni la cui piattaforma contiene quella del gioco (o senza piattaforme).
4. Per ogni posizione applicabile si cammina da `dir` fino a `MAX_WALK_DEPTH` livelli e
   `MAX_SCOPE_FILES` file; restano i file che combaciano con `include` e non con `exclude`.
   Una posizione `per_game` senza file è semplicemente vuota (il gioco non ha ancora salvato).
5. Un ambito sopra `MAX_SCOPE_BYTES` non si versiona da solo a fine sessione (`TOO_LARGE`): lo
   si può fare a mano.

Il nome `{stem}` è quello del file principale del gioco; per una playlist `.m3u` è quello della
playlist, come fa RetroArch. Un gioco in uno zip usa il nome dello zip.

## 4. Livelli di accesso (RF-81)

L'accesso ai file è un **tratto** del core (`FileAccess`: elenca, leggi a blocchi, scrivi in modo
atomico, cancella) che l'app realizza. Il core decide il livello dal percorso:

| Livello | Quando | Cosa serve |
| --- | --- | --- |
| Diretto | il percorso non sta in `Android/data` né in `Android/obb` | Accesso a tutti i file (`MANAGE_EXTERNAL_STORAGE`); prima di Android 11 il permesso di archivio |
| Ristretto | il percorso ha due segmenti consecutivi `Android/data` o `Android/obb` | **Shizuku**, facoltativo: installato, in esecuzione e con il permesso dato al launcher. Il launcher usa un suo servizio di file che gira con i diritti di Shizuku (lo stesso servizio mette anche le cartelle dei giochi PC in `Android/data`, `pc-games.md` §3.6) |
| Cartella dell'utente | l'utente sceglie la cartella dell'emulatore | Il livello è quello della cartella scelta |

**La base di un emulatore** si sceglie così: 1. la cartella dell'utente, se c'è; 2. la prima base
candidata che il suo livello permette di leggere **ed esiste**; 3. nessuna. Se nessuna esiste e
almeno una era fuori portata per il livello, l'esito è quello del livello mancante (§5); se tutte
erano raggiungibili ma assenti, `FOLDER_NOT_FOUND` (l'emulatore è installato ma non ha ancora
salvato, o la cartella è altrove: l'app propone di sceglierla).

La cartella scelta dall'utente resta in `save_folders` (un percorso per emulatore); si toglie
dalla stessa schermata.

## 5. Raggiungibilità: codici

| Codice | Significato | Cosa mostra l'app |
| --- | --- | --- |
| `READY` | la base si legge | niente |
| `NEEDS_ALL_FILES` | serve l'accesso a tutti i file | apre la pagina di sistema del permesso |
| `SHIZUKU_NOT_INSTALLED` | `Android/data`, Shizuku assente | spiega che i salvataggi di questo emulatore stanno in una cartella protetta e che Shizuku è facoltativo |
| `SHIZUKU_NOT_RUNNING` | Shizuku installato ma fermo | dice di avviarlo |
| `SHIZUKU_NO_PERMISSION` | Shizuku attivo, permesso non dato | chiede il permesso |
| `FOLDER_NOT_FOUND` | nessuna base esiste | propone di scegliere la cartella |
| `NOT_INSTALLED` | emulatore non installato | non si mostra |

Un emulatore non raggiungibile **non è un errore**: la Vault lo elenca con il motivo e il tab
del gioco dice che i suoi salvataggi non sono raggiungibili; gli snapshot già presi restano.

## 6. Snapshot (RF-58)

**Contenuto.** Per ogni file dell'ambito: percorso relativo a `dir`, dimensione, SHA-256, data di
modifica. I byte vanno nel negozio dei blob **mentre si leggono** (streaming, `READ_CHUNK_BYTES`
per volta, un solo passaggio: calcolo dell'hash e copia insieme); un blob già presente non si
riscrive, quindi due versioni condividono ciò che non è cambiato.

**Impronta dell'ambito (digest).** SHA-256 del testo formato da una riga per file, in ordine
crescente per i byte del percorso: `<percorso>\t<dimensione>\t<sha256>\n`. La data di modifica
**non** entra: copiare un file senza cambiarlo non fa una versione nuova.

**Regole.**

- Se il digest è uguale a quello dell'ultimo snapshot dell'ambito, non se ne crea uno (`UNCHANGED`).
- Un ambito senza file non fa uno snapshot (`EMPTY`).
- **Motivi**: `manual` (l'utente), `session_end` (automatico, §6.1), `before_restore` (sicurezza,
  §7), `import` (§8).
- **Fissata** (pinned): non si pota mai e non conta nel limite. Si fissa e si libera da una voce.
- **Etichetta** facoltativa, scelta dall'utente (al massimo `MAX_LABEL_CHARS`).
- **Potatura** dopo ogni snapshot nuovo, per ambito e motivo, **solo tra le non fissate**: restano
  gli ultimi `KEEP_SESSION_END` automatici, `KEEP_BEFORE_RESTORE` di sicurezza, `KEEP_MANUAL`
  manuali e importati. Poi si cancellano i blob che nessuno snapshot usa più.

### 6.1 Snapshot a fine sessione

Quando il launcher conta la fine di un gioco (evento `GameEnded`), il Pod chiede al core uno
snapshot di tutti gli ambiti raggiungibili che riguardano quel gioco (le sue posizioni per gioco e
le condivise della sua console), con motivo `session_end`. Non è un errore se manca qualcosa: il
risultato è un elenco di esiti per ambito (`CREATED`, `UNCHANGED`, `EMPTY`, `UNREACHABLE`,
`TOO_LARGE`, `FAILED`), e il Pod mostra un avviso breve (`toast`) solo se è stato creato qualcosa
o se l'emulatore non è raggiungibile. L'opzione si spegne nelle impostazioni del Pod.

## 7. Ripristino sicuro (RF-59)

Ripristinare uno snapshot **sostituisce lo stato attuale dell'ambito**. Ordine, e nessun passo si
salta:

1. **Controllo dei blob**: ogni file dello snapshot esiste nel negozio e il suo SHA-256 torna
   (`BLOB_MISSING`, `BLOB_CORRUPT`). Nulla si tocca prima che tutto sia a posto.
2. **Copia di sicurezza**: lo stato attuale diventa uno snapshot `before_restore`. Se fallisce il
   ripristino si ferma (`SAFETY_FAILED`); se l'ambito è vuoto non c'è nulla da salvare.
3. **Scrittura**: ogni file va in un file temporaneo accanto alla destinazione e poi si rinomina;
   la data di modifica è quella registrata. Una scrittura che fallisce ferma il ripristino
   (`WRITE_FAILED`): la copia di sicurezza resta ed è il modo di tornare indietro.
4. **Verifica**: ogni file scritto si rilegge e l'SHA-256 deve tornare (`VERIFY_FAILED`).
5. Per una posizione `per_game` i file dell'ambito che esistono adesso e **non** sono nello snapshot
   si cancellano (lo stato diventa quello dello snapshot, la copia di sicurezza li ha); per una
   `shared` non si cancella nulla.

L'interfaccia chiede conferma, ricorda di chiudere l'emulatore e mostra il numero della copia di
sicurezza a fine ripristino.

## 8. Importa ed esporta (RF-59)

- **Esporta in ZIP**: `<emulatore>-<posizione>[-<titolo>]-<data>.zip` con `zlsaves.json` e i file
  sotto `files/`. `zlsaves.json`: `format: "zl-saves"`, `version: 1`, `emulator`, `location`,
  `kind`, `platform`, `title` (facoltativo), `created`, `files: [{path, size, sha256}]`.
- **Esporta grezzo**: i file con la loro struttura di cartelle in una cartella, senza manifesto.
- **Importa ZIP**: legge `zlsaves.json`, controlla i percorsi (`UNSAFE_PATH`: assoluti, `..`, `\`,
  voci doppie, voci fuori da `files/`), i limiti (`MAX_IMPORT_FILES`, `MAX_IMPORT_BYTES`,
  `IMPORT_TOO_LARGE`) e che ogni SHA-256 dichiarato torni (`HASH_MISMATCH`). Crea uno snapshot con
  motivo `import` per l'ambito scelto dall'utente (di norma quello del manifesto); **non
  sovrascrive nulla**: per usarlo si ripristina, con le regole del §7. Uno ZIP senza manifesto è
  `NOT_A_SAVES_ZIP`.
- **Importa grezzo**: un file o una cartella scelti dall'utente diventano uno snapshot `import`
  dell'ambito, con i percorsi relativi alla cartella (o il solo nome del file).
- Le cartelle di esportazione stanno in `Download/ZLauncher/saves/` dell'archivio condiviso.

## 9. Negozio e database

Sotto la cartella dei dati dell'app: `saves/blobs/<2 cifre>/<sha256>` (i blob), `saves/tmp/` (file
in corso, svuotato all'avvio). Il database (migrazione 19) ha `save_snapshots`
(id, emulatore, posizione, gioco, console, momento, motivo, etichetta, fissato, digest, dimensione,
numero di file), `save_snapshot_files` (snapshot, percorso, dimensione, SHA-256, data) e
`save_folders` (emulatore, percorso). Cancellare uno snapshot cancella le sue righe; i blob non più
usati si eliminano dopo ogni cancellazione.

## 10. Interfaccia (RF-33, RF-60)

- **Tab "Salvataggi"** nella scheda del gioco: le posizioni del gioco con i file trovati, l'ultimo
  snapshot, "Crea snapshot", l'elenco delle versioni (fissa, ripristina, esporta, elimina) e gli
  avvisi di raggiungibilità. Tutti i dialoghi sono quelli del Pod (`PodDialog` e `PadButton`),
  navigabili col pad.
- **Vault** (voce nel menu Start): per console, gli ambiti con snapshot; un riquadro in alto con gli
  emulatori non raggiungibili e il motivo; da qui si sceglie la cartella di un emulatore, si
  concede il permesso di Shizuku, si importa uno ZIP.
- Un **badge** non è dichiarato: il Pod non ha un testo breve utile.

## 11. Codici degli errori

`UNREACHABLE` (con il codice di §5), `NO_SUCH_SNAPSHOT`, `NO_SUCH_LOCATION`, `NO_GAME_KEY`,
`BLOB_MISSING`, `BLOB_CORRUPT`, `SAFETY_FAILED`, `WRITE_FAILED`, `VERIFY_FAILED`, `READ_FAILED`,
`UNSAFE_PATH`, `NOT_A_SAVES_ZIP`, `IMPORT_TOO_LARGE`, `HASH_MISMATCH`, `TOO_LARGE`, `IO`.
