# Backup e ripristino (RF-71)

Un backup è **un solo file ZIP** che contiene tutta la configurazione del launcher: si può
copiare su un altro dispositivo, aprire con qualunque programma di archivi e ripristinare. Questo
documento è il contratto del formato; le costanti regolabili sono in `zl-config/src/backup.rs`,
il codice in `crates/zl-backup`.

## 1. Cosa contiene

| Voce | Dove nel ZIP | Sempre? |
| --- | --- | --- |
| Database SQLite (libreria, impostazioni, cartelle scelte, cartelle dei salvataggi per emulatore, ore giocate, collezioni, versioni dei salvataggi) | `db/library.db` | sì |
| Temi e pack installati | `files/themes/`, `files/assets/` | sì |
| Grafica propria dell'utente (smart folder, immagini scelte) | `files/user/` | sì |
| Jingle | `files/jingles/` | sì |
| Caveau dei salvataggi (i file delle versioni) | `files/saves/` | **a scelta** (gruppo `saves`, può essere grande) |
| Immagini scaricate (copertine, hero, screenshot) | `files/media/` | **a scelta** (gruppo `media`) |
| Manifest | `manifest.json` | sì |

Non ci sono: le cache scaricabili (`metadata/`, titledb, GameTDB, libretro), la musica di serie
(`default-music/`), le cartelle di lavoro (`import-staging/`, `restore-staging/`), i Pod
installati (si reinstallano dallo store; il loro stato nel database sì) e i file di rete
(`*-wal`, `*-shm`).

Le **cartelle delle ROM e dei salvataggi scelte dall'utente** sono percorsi dentro il database
(`rom_roots`, `save_folders`, impostazioni): il backup salva i percorsi, **non** i file delle ROM
né i salvataggi vivi degli emulatori (quelli sono nel caveau, gruppo `saves`).

Le **serie delle prestazioni** (`perf_runs`, `docs/spec/perf.md`) sono nel database ma **non nel
backup**: nella copia la tabella è svuotata e il file ricompattato. La scelta "registra sempre
questo gioco" (`perf_games`) resta.

### Il database è una copia coerente

Il database non si copia come file: si usa `VACUUM INTO`, che legge un'istantanea unica anche
mentre un'altra connessione scrive (modalità WAL). La copia ha un solo file, la stessa
`user_version` e nessun segreto (vedi §2).

## 2. I segreti

Le chiavi (SteamGridDB, Steam Web API, RetroAchievements, account ScreenScraper) stanno nel
Keystore di Android e **non entrano mai in un backup**, né in chiaro né cifrate. Scelta
motivata:

- Il backup è un file che l'utente copia in cartelle condivise, cloud, altri telefoni: ciò che
  contiene deve essere innocuo se finisce in mano ad altri.
- Una cifratura con passphrase sposterebbe la sicurezza sulla passphrase scelta dall'utente
  (spesso debole), e richiederebbe una derivazione (Argon2/scrypt) e un AEAD in più, cioè più
  codice e più superficie d'errore per un guadagno piccolo: le chiavi si riscrivono in
  pochi secondi.
- Le chiavi del Keystore sono legate al dispositivo: su un altro dispositivo vanno comunque
  reinserite.

Il manifest dichiara `"secrets": "excluded"`. Dopo un ripristino l'app dice all'utente di
reinserire le chiavi. Le righe delle impostazioni che le vecchie versioni usavano per le chiavi
(`zl-config`, `SECRET_SETTING_ROWS`) sono svuotate nella copia del database.

## 3. Il manifest (`manifest.json`)

```json
{
  "format": "zl-backup",
  "version": 1,
  "kind": "manual",
  "app_version": "0.2.0",
  "schema_version": 19,
  "created": 1767225600,
  "data_dir": "/data/user/0/dev.zlauncher/files",
  "storage_roots": ["/storage/emulated/0", "/storage/1A2B-3C4D"],
  "groups": ["saves"],
  "secrets": "excluded",
  "entries": [
    { "path": "db/library.db", "size": 1048576, "sha256": "..." }
  ]
}
```

- `format` è sempre `zl-backup`; `version` è la versione del **formato**, intera.
- `kind`: `manual`, `automatic` o `safety` (copia di sicurezza prima di un ripristino).
- `schema_version` è la `user_version` del database nel backup; `app_version` la versione
  dell'app che l'ha scritto.
- `created` in secondi Unix; `data_dir` e `storage_roots` servono a rimappare i percorsi (§5).
- `groups` elenca i gruppi facoltativi inclusi (`saves`, `media`).
- `entries` elenca **ogni** file del ZIP tranne il manifest, con dimensione e SHA-256 esadecimale
  minuscolo. Un file nel ZIP non elencato, o elencato e assente, rende il backup danneggiato.
- I percorsi sono relativi, con `/`, senza `..`, senza `/` iniziale e senza nomi riservati.

### Versioni del formato

Si aggiungono campi opzionali **senza** cambiare `version` (chi legge ignora i campi che non
conosce). Si alza `version` solo per un cambiamento che un lettore vecchio leggerebbe in modo
sbagliato. Un'app **rifiuta** un backup con `version` maggiore della sua (`newer_format`) e un
file che non è un backup (`not_a_backup`); legge sempre i formati più vecchi.

## 4. Creare un backup

1. Si prende la copia coerente del database in un file temporaneo accanto alla destinazione.
2. Si scorrono le cartelle dei gruppi scelti (i collegamenti simbolici sono saltati) e si
   scrivono nel ZIP calcolando lo SHA-256 mentre si leggono.
3. Il manifest si scrive per ultimo. Il file si crea con nome temporaneo e si rinomina solo a
   fine lavoro: un backup interrotto non lascia un ZIP che sembra valido.

Nome del file: `ZLauncher-<tipo>-<AAAAMMGG>-<HHMMSS>.zip` (data in UTC), per esempio
`ZLauncher-manual-20260105-103000.zip`. Il tipo e la data si leggono dal nome, così l'app elenca e
sfoltisce senza aprire i file (anche in una cartella SAF).

Cartella predefinita: `Download/ZLauncher/backup/` sull'archiviazione condivisa. Con "Accesso a
tutti i file" si scrive lì; altrimenti l'utente sceglie una cartella con SAF e l'app crea il file
nella cache e lo copia nella cartella scelta.

**Backup automatico settimanale** (spento di default): all'avvio dell'app, se è acceso e
l'ultimo backup `automatic` ha più di 7 giorni, se ne crea uno e si tengono gli ultimi 4. Non c'è
nessun servizio in primo piano né lavoro in background a app chiusa.

## 5. Ripristinare

L'ordine è fisso e nulla di ciò che c'è sul dispositivo cambia prima del passo 5.

1. **Leggere e verificare.** Si legge il manifest (rifiuto se `not_a_backup` o `newer_format`),
   poi si rilegge ogni voce controllando dimensione e SHA-256. Una voce che non torna è
   `damaged`, con il nome della voce. Nomi che escono dalla cartella sono `unsafe_entry`.
2. **Copia di sicurezza.** Si crea un backup `safety` dello stato attuale, con tutti i gruppi (il
   caveau e le immagini che il ripristino sostituisce non devono andare persi). Se fallisce, il
   ripristino non parte. Se ne tengono gli ultimi 3.
3. **Estrarre in una cartella di lavoro** (`restore-staging/`) con `zl-archive`, che controlla i
   percorsi e annulla tutto in caso di errore.
4. **Preparare il database estratto**:
   - **migrazioni**: se è più vecchio dello schema attuale viene portato all'ultimo; se è più
     nuovo il ripristino si ferma (`newer_database`);
   - **percorsi**: si riscrivono in un colpo solo (`rom_roots`, `games`, `game_files`,
     `game_media`, `rom_hashes`, `achievement_games`, `save_folders` e le impostazioni di
     percorso) secondo le regole sotto;
   - **caveau**: se il backup non contiene il gruppo `saves`, le versioni nel database sono
     rimosse (non devono puntare a file assenti) e la cartella `saves/` attuale resta com'è.
5. **Sostituire.** Con il database chiuso, ogni voce (database e cartelle dei gruppi) si
   sposta da parte (`.pre-restore`), si mette al suo posto la nuova, e solo alla fine si
   cancella ciò che era stato messo da parte. Se un passo fallisce, tutto ciò che è stato
   spostato torna com'era. Le cartelle dei gruppi facoltativi non inclusi nel backup non si
   toccano; quelle sempre incluse, se assenti nel backup, si svuotano.
6. Si riapre il database, si scarta la cache del tema e l'app ricarica tutto.

### Rimappatura dei percorsi

Il database contiene percorsi assoluti. Si rimappano così, in quest'ordine:

1. Il prefisso `data_dir` del backup diventa la `data_dir` attuale (stesso dispositivo dopo una
   reinstallazione, o altro dispositivo).
2. Per ogni radice `storage_roots` del backup:
   - se esiste ancora tra le radici attuali, i percorsi restano;
   - se è la memoria interna (`/storage/emulated/N`, `/sdcard`), diventa la memoria interna
     attuale;
   - se è un volume rimovibile (`/storage/XXXX-XXXX`) non più presente: se nel backup ce n'è
     uno solo senza corrispondente e sul dispositivo ce n'è uno solo senza corrispondente, si
     abbinano; altrimenti **non è rimappabile**.
3. Un percorso che non sta sotto nessuna radice nota (un URI `content://`, un percorso
   estraneo) resta com'è.

Ciò che non si rimappa **resta com'è e viene riportato**: il rapporto del ripristino elenca le
cartelle ROM e le cartelle dei salvataggi non rimappabili (i giochi sotto una radice mancante
compaiono come "mancanti" alla prima scansione, senza perdere ore giocate né preferiti). I
permessi SAF concessi su un altro dispositivo non si trasferiscono: la radice va riaggiunta.

## 6. Eventi e codici

Il core manda **eventi strutturati**, mai frasi (le traduzioni sono nell'app):

- Avanzamento: fase (`database`, `files`, `verify`, `safety`, `extract`, `remap`, `swap`), byte
  fatti e byte totali.
- Errori (`code`): `not_found`, `not_a_backup`, `newer_format`, `damaged` (con la voce),
  `unsafe_entry`, `too_large`, `newer_database`, `no_space`, `cancelled`, `busy`, `io`,
  `database`.

## 7. Cosa non fa

- Non salva le ROM, i salvataggi vivi degli emulatori, le impostazioni degli emulatori, i Pod
  installati, né i segreti.
- Non sincronizza e non cifra (la sincronizzazione sul PC è RF-72).
