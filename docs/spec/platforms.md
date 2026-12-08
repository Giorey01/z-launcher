# Database di piattaforme, emulatori e profili di lancio

Due file JSON in `data/`, incorporati nell'APK (`include_str!` nel crate `zl-platforms`) e
aggiornabili da una cartella su disco o da un URL senza un nuovo APK: vince la copia con `version`
più alta, purché `schema` coincida con quello che la build capisce (oggi `1`). Una copia rotta,
di altro schema o incoerente con l'altro file non viene usata e l'app resta sulla copia incorporata.

I file sono generati da `scripts/convert_esde.py` (fonte: ES-DE, MIT, vedi `NOTICE`) più i dati
osservati su dispositivo (`docs/reference/launch-observed.md`). Non si modificano a mano: si corregge
il convertitore e si rigenera.

```bash
python3 -I scripts/convert_esde.py es_find_rules.xml es_systems.xml data
```

## `platforms.json`

Campi di primo livello: `schema`, `version`, `sources`, `platforms`, `folders` (facoltativo).

Ogni piattaforma:

| Campo | Significato |
| --- | --- |
| `id` | nome cartella Cocoon in minuscolo (`psx`, `snes`, `tg16`...). Gli id non Cocoon hanno `cocoon: false` |
| `name` | nome in inglese |
| `extensions` | estensioni dei file di gioco, minuscole, senza punto; anche multi-parte (`p8.png`). Per le piattaforme a file tag sono le estensioni dei tag |
| `aliases` | altri nomi accettati ovunque ci sia un id (id ES-DE come `sfc`, `megadrive`, `pcengine`) |
| `multi_disc` | i giochi sono più dischi legati da un `.m3u` |
| `uses_both_screens` | facoltativo, `false` se manca: i giochi usano entrambi gli schermi di una console a doppio schermo (DS, 3DS, GamePad di Wii U); la dashboard degli overlay non si mostra e si ripiega sulla bolla (`docs/spec/overlay.md` §4) |
| `released` | facoltativo: anno in cui la piattaforma è uscita (nel primo mercato); lo schermo in alto lo mostra sotto il nome della cartella. Manca per motori, runtime e raccolte |
| `tag_files` | `{ext, key}`: estensione del file tag e chiave che porta (`steamappid`, `localgameid`, `scummvm_id`, `vita_game_id`, `moonlight_id`, `titleId`) |

Gli id si confrontano **senza distinguere le maiuscole** (sul dispositivo si vedono cartelle `Ps2`,
`Wii`, `Switch`): `PlatformDb::platform(nome)` abbassa le maiuscole e risolve gli alias.
I giochi che sono cartelle (Wii U, Xbox 360, Switch) non hanno estensione di file: il chiamante
passa il file da lanciare (per Wii U il `code/*.rpx`).

### Cartelle che raggruppano più piattaforme

`folders` elenca le cartelle della Home che mostrano insieme i giochi di più piattaforme. Ognuna ha
`id`, `name` e `platforms` (id canonici, nell'ordine in cui si cerca l'artwork della cartella).
Oggi c'è `pcgames` ("PC") con `windows` e `steam`: tutti i giochi PC stanno in una cartella sola,
qualunque client li lanci.

- Ogni gioco **tiene la sua piattaforma**: lancio, emulatore predefinito e impostazioni restano
  quelli di `steam` o di `windows`. La cartella cambia solo come si presenta la libreria.
- L'id di una cartella non può essere l'id o l'alias di una piattaforma (`pc` è alias di `dos`),
  una piattaforma sta al massimo in una cartella, una cartella non è vuota.
- Chiedere i giochi di una cartella dà quelli di tutte le sue piattaforme; chiedere quelli di una
  piattaforma membro dà solo quella.
- Artwork della cartella: quello con l'id della cartella, poi quello di ciascuna piattaforma
  membro, immagine per immagine (icona, hero, logo).

### App Android dentro una console (recomp e port)

Un'app Android che è un gioco di una console (un recomp o un port) sta nella cartella di quella
console con un file `.localgameid` (nome del file = titolo, riga `[localgameid] <package>`), lo
stesso formato che Cocoon usa per `windows/`.

- Ogni cartella di console accetta `.localgameid`, non solo `windows/`.
- Se la piattaforma non usa `localgameid` nei suoi file tag (cioè non è Windows, dove ES-DE e
  GameNative gli danno un altro significato) e il valore è un nome di package (almeno due parti
  separate da punti, ciascuna che comincia con una lettera), il gioco **avvia l'app stessa**:
  `MAIN` + `LAUNCHER` verso il package, flag `new_task`, profilo riportato `android/app`, scelta
  `android_app`. Nessun emulatore, nemmeno quello predefinito della console.
- "Sposta in una console" (menu Y di un'app nel cassetto) scrive quel file nella cartella della
  console dentro la prima cartella dei giochi attiva (se esiste già con qualunque maiuscola o
  alias la riusa, se no crea `<id>`), poi riscansiona. "Togli dalla console" cancella il file. Il
  file è l'unico record: sopravvive a reinstallazioni e backup e lo leggono gli altri launcher.
- L'id `android` è riservato: nessun emulatore può usarlo.

#### Versione nativa di un gioco della stessa console

Se nella stessa console c'è anche il gioco da cui l'app viene (la ROM), le due voci sono un solo
gioco: l'app esce dalla griglia e diventa un altro modo di avviare la ROM (`ports` della voce).

- Sono lo stesso gioco se hanno lo stesso title id Switch di base (letto dai nomi come
  `[0100…]`, aggiornamenti e DLC riportati alla base) o, se a una delle due manca, lo stesso
  titolo senza i tag del nome del file, in minuscolo e con sole lettere e cifre. Per chiamare il
  file dell'app basta quindi il titolo del gioco (`Kirby and the Forgotten Land.localgameid`).
- Al primo avvio della ROM il piano è "scegli come avviarlo" (emulatore o una delle versioni
  native) e la risposta resta per quel gioco (impostazione `game.runner.<id>`: `emulator` o il
  package). Se l'app scelta non c'è più si chiede di nuovo. Il menu Y del gioco ha "Avvia con…"
  per cambiare.
- La sessione e il tempo di gioco restano sulla voce della ROM anche quando parte l'app.

## `emulators.json`

Primo livello: `schema`, `version`, `sources`, `default_preference`, `preferences`, `emulators`.

**Preferenze (dati, non codice).** `preferences[platform]` è una lista ordinata di
`{emulator, core?}` e decide il default proposto all'onboarding: gli emulatori standalone per i
sistemi pesanti (ps2, psp, gc, wii, switch, dreamcast, n3ds, nds...), RetroArch per quelli
retro. Le piattaforme senza lista usano `default_preference` (RetroArch) e poi gli altri emulatori
installati in ordine alfabetico di id.

Ogni emulatore: `id`, `name`, `kind` (`standalone` | `retroarch`), `packages`, `platforms`,
`profiles`, e per RetroArch `cores`; facoltativi `saves`, `release` e `pc_import`.

- `pc_import`: `{strategy, profile?, drives?, default_storage?, steam_library?}`, il client sa far partire giochi PC da un exe e la
  pipeline di `docs/spec/pc-games.md` sa come registrarvi una cartella. Strategie: `scanned_folder`
  (il client scansiona una cartella di giochi: la cartella del gioco deve esserne una
  sottocartella immediata), `scanned_folder_with_id` (come `scanned_folder`, e la pipeline scrive il
  `.gamenative` con l'id del gioco), `boot_exe` (nessuna registrazione, il client avvia l'exe dato col
  percorso Windows), `desktop_shortcut` (la pipeline scrive un `.desktop`) e `manual_id` (nessuna
  registrazione possibile: l'utente aggiunge il gioco nel client e dà l'id); `boot_exe` e `desktop_shortcut`
  usano un contenitore scelto dall'utente. Una strategia entra nei dati solo insieme al codice che
  la esegue. `profile` è il profilo che lancia i giochi PC del client scelti col tag `pc_client`
  (senza, il primo che lancia la piattaforma). `drives` (obbligatorio per le strategie con
  contenitore, vietato per le altre) è l'elenco `{letter, root}`: lettera maiuscola unica e
  cartella Android assoluta senza `/` finale (`D` = `/storage/emulated/0/Download`); serve a
  `{pc_winpath}`. Il caricamento controlla lettere e radici (`bad_pc_drives`), che `profile`
  esista e lanci `windows` (`unknown_pc_profile`) e che solo un client con unità usi `{pc_winpath}`
  (`pc_winpath_without_drives`). `default_storage` è la cartella giochi di serie del client relativa
  alla radice di un volume (`bad_pc_default_storage`); `steam_library` è la cartella dei manifest di
  Steam del client relativa alla radice di un volume, da cui si importano i giochi installati lì
  (`docs/spec/pc-games.md` §3.7): percorso relativo semplice, e il client deve avere un profilo per
  `steam` (`bad_pc_steam_library`).

- `packages`: `{package, activity?, verified}`. Più voci coprono varianti e fork (RetroArch
  `aarch64`/`ra32`/base, Dolphin, PPSSPP e Gold, melonDS e il suo fork). La prima installata si
  usa. L'activity è sempre il nome di classe completo. Pacchetti "mimetizzati" di ES-DE (build
  camuffate come app di benchmark o giochi famosi) sono esclusi: darebbero falsi positivi.
- `cores`: id piattaforma → lista di `{id, name, file}` in ordine di preferenza (il primo è il
  default). `file` è il nome della libreria nella cartella dei core di RetroArch.
- `profiles`: modi di lanciare.

### Profilo

| Campo | Significato |
| --- | --- |
| `id`, `label`, `platforms` | identità e piattaforme lanciate |
| `rom_access` | forma in cui serve il ROM: `path` (`{rom}`), `file_uri` (`{rom_uri}`), `content_uri` (`{rom_provider}`, FileProvider nostro), `saf` (`{rom_saf}`), `none` (guidato dai tag) |
| `uses_core` | il profilo usa `{core}`/`{core_path}` (solo RetroArch) |
| `intent` | descrizione dell'intent, sotto |
| `pc_client_only` | (facoltativo, falso se manca) il profilo funziona solo per un gioco PC il cui tag `pc_client` nomina il suo emulatore: non è mai un candidato per la piattaforma, quindi non trasforma un solo client installato in una scelta |
| `verified` | una fonte conferma l'intent |
| `source` | `es-de`, `es-de+device`, `upstream` (letto nel sorgente pubblico dell'app: solo l'interfaccia dell'Intent, mai codice), `manual` |
| `verified_on` | data in cui un gioco è partito davvero su un dispositivo |
| `note` | differenze dalla fonte o dubbi |

`intent`: `action`, `category[]`, `data`, `mime`, `extras[]`, `flags[]`, `clip_data`, `uri_grants[]`.

- Extra tipizzati: `{key, type: "string"|"bool"|"int"|"string_array", value, optional?}`. Per `int` il valore
  è un numero o un template che dopo la sostituzione deve essere un intero. `optional` (falso se manca)
  fa saltare l'extra, invece di far fallire il lancio, quando una variabile o un tag del suo valore manca
  (`missing_variable`, `missing_tag`); ogni altro errore resta un errore. Lo usa `container_config` di
  `gamenative-custom-game`.
- `flags` ammessi: `clear_task`, `clear_top`, `new_task`, `no_animation`,
  `grant_read_uri_permission`, `grant_write_uri_permission`.
- `clip_data`: `{uri, mime}`, ClipData da allegare (serve a Eden: l'URI sta anche lì).
- `uri_grants`: `[{uri, read, write, optional}]`: permessi che il launcher concede al pacchetto di
  destinazione con `grantUriPermission` **prima** del lancio. `optional` salta la concessione se
  il chiamante non ha la variabile (di solito `{rom_saf_tree}`). `prefix` (facoltativo, `false`)
  concede anche gli URI sotto quello (`FLAG_GRANT_PREFIX_URI_PERMISSION`): serve per un albero da
  cui l'app apre i file per nome (Dolphin con `{rom_saf_path}`).

### Variabili

`{rom}` percorso, `{rom_uri}` `file://`, `{rom_saf}` documento SAF, `{rom_saf_tree}` albero SAF
concesso dall'utente, `{rom_saf_path}` quell'albero seguito dal percorso del file sotto di esso con
i nomi non codificati (`…/tree/primary%3AGames/wii/A B.rvz`: la forma con cui Dolphin apre i file
delle sue cartelle, che risolve anche i percorsi relativi di un descrittore di mod `.json`; manca se
un nome contiene `%`), `{rom_saf_title}` l'URI documento della cartella del titolo (per un file in
una cartella `code`, come un gioco Wii U estratto con `code/`, `content/` e `meta/`, la cartella che
la contiene; altrimenti il file stesso), `{rom_provider}` `content://` del FileProvider, `{rom_name}` nome senza
l'ultima estensione, `{rom_file}` nome del file, `{rom_dir}` cartella del file, `{platform}`,
`{platform_dir}` cartella della piattaforma, `{package}` pacchetto installato scelto, `{core}` file
del core, `{core_path}` percorso assoluto del core (`/data/data/<package>/cores/<core>`),
`{tags.NOME}` tag del gioco, `{tag_uri.NOME}` tag che contiene un percorso, consegnato come URI
`file://` codificato come `{rom_uri}` (serve a `droiddeck-exe`: il percorso dell'exe sta nel tag
`exe` del gioco, non c'è un ROM), `{pc_winpath}` percorso Windows dell'exe del tag `exe` attraverso
le unità `pc_import.drives` del client (`D:\Giochi\Foo\foo.exe`; vince la radice più lunga;
`missing_tag exe` senza tag, `outside_drives` se nessuna unità lo contiene, `missing_variable` per un
client senza unità), `{pc_container_config}` il JSON `{"executablePath":"<tag pc_exe_rel>"}` che
GameNative legge come `container_config` (il percorso dell'exe relativo alla cartella del gioco, con l'escape
di virgolette e backslash; `missing_tag pc_exe_rel` senza tag, quindi serve a un extra `optional`).
Una variabile sconosciuta è un errore **al caricamento** del database
(`bad_template`) e al lancio (`unknown_variable`); un valore che il chiamante non ha dato è
`missing_variable`/`missing_tag`, mai una stringa vuota.

Il caricamento controlla anche: id unici, piattaforme esistenti, flag noti, `rom_access`
coerente con le variabili usate, uso dei core solo in RetroArch (con un core per ogni piattaforma del
profilo), id di emulatori, profili e core senza `/` né spazi (servono alla chiave `emulatore/profilo/core`),
`}` senza `{` nei template, preferenze che puntano a piattaforme, emulatori e core esistenti.
Un tag, un URI o un percorso ROM vuoti (o solo spazi) valgono come mancanti: mai una stringa vuota.

### Fonte delle release (`release`, RF-12)

Campo facoltativo di un emulatore: dove il progetto pubblica l'APK più recente, così il gestore
(Impostazioni, Emulatori, Aggiornamenti) può dire se c'è una versione nuova e scaricarla. Senza
`release` l'emulatore non compare nell'elenco: succede quando il progetto non pubblica un APK
(solo store) e non si usano mai copie di terzi. Campi comuni:

- `package`: il pacchetto che l'APK installa, uno dei `packages` dell'emulatore. Le varianti
  firmate in modo diverso (Play Store, `legacy`) non sono sostituibili tra loro: si sceglie quella
  che il progetto firma per il canale diretto e lo si dice in `note`.
- `kind`: `github`, `forgejo` o `index`.
- `version_pattern`: espressione regolare che trova la versione in un tag e nel `versionName`
  installato; senza, la prima sequenza di numeri separati da punti (`v1.20.4` dà `1.20.4`).
  Versioni che non si leggono danno lo stato "sconosciuto", mai un aggiornamento inventato.
- `verified`: l'indirizzo e il nome dell'asset sono stati provati sulla fonte viva.
- `note`: cosa deve sapere chi aggiorna a mano.

Per tipo:

- `github`: `repo` (`proprietario/nome`), `asset` (espressione regolare del nome del file arm64),
  `prereleases` (falso di default). Si usa `releases/latest`, o l'ultima release se `prereleases`
  è vero. L'API dà lo SHA-256 di ogni asset (`digest`): il download lo verifica.
- `forgejo`: come `github` più `host` (senza schema); stessa forma dell'API v1 di Forgejo e Gitea,
  senza checksum.
- `index`: `index_url` (pagina che elenca le versioni), `list_pattern` (espressione regolare con
  un gruppo che cattura una versione), `download_url` (con `{version}` al posto della versione). La
  versione più alta trovata vince. Senza checksum.

Le richieste sono condizionali (`ETag`, `If-None-Match`) e la risposta si tiene in cache per
`CACHE_TTL_SECS` (`zl-config/src/emulators.rs`). Un `release` incoerente (pacchetto che
l'emulatore non ha, repository mal formato, indirizzo non `https`, `download_url` senza
`{version}`) è `Invalid{bad_release_source}` e l'aggiornamento della lista viene rifiutato.

## Ordine di scelta (RF-08)

1. override del gioco; 1b. il client scelto per quel gioco PC (tag `pc_client` con l'id
dell'emulatore, scritto dalla pipeline dei giochi PC o dall'importazione dei giochi installati nel
client): vale il profilo che `pc_import.profile` indica se lancia la piattaforma del gioco, altrimenti
il primo di quell'emulatore che la lancia (un gioco `steam` di DroidDeck usa `droiddeck`, un exe
`droiddeck-exe`), se l'emulatore è installato, altrimenti si passa oltre (`by` = `pc_client`);
2. default della piattaforma; 3. regola per estensione (suffisso più lungo:
`a.p8.png` prova `p8.png` poi `png`); 4. se resta un solo profilo installato lo si usa, altrimenti
`NeedsChoice { candidates }` e si chiede all'utente (lista vuota: nessun emulatore installato).
Un riferimento a un emulatore non installato o a un profilo che non lancia la piattaforma viene
saltato. I candidati sono ordinati secondo `preferences`; RetroArch dà un candidato per core.

## Differenze tra ES-DE e il dispositivo

Dove l'intent osservato (AYN Thor, Android 13, 24 novembre 2026) differisce da ES-DE, vince
l'osservato; i profili toccati hanno `source: es-de+device` e `verified_on`.

| Emulatore | ES-DE | Osservato (adottato) |
| --- | --- | --- |
| RetroArch | nessuna action | `VIEW`; extra `DATADIR`, `SDCARD`, `EXTERNAL`, `APK`, `IME` esistono ma non se ne conoscono i valori, quindi non sono nel profilo |
| Eden / Eden Nightly | `data` = URI del FileProvider | URI SAF, flag nuovo task + niente animazione + lettura URI, ClipData `application/octet-stream` |
| Azahar | nessuna action | `VIEW`; restano i flag `clear_task`/`clear_top` di ES-DE |
| Dolphin | `TvMainActivity` + categoria LEANBACK | `ui.main.MainActivity`, `MAIN`, nessuna categoria |
| Cemu | nessuna action | `VIEW` sul file `code/*.rpx` |
| PPSSPP, melonDS, AetherSX2 (pacchetto di NetherSX2) | uguale | confermato |

I flag di Azahar e di AetherSX2 non sono stati osservati. Tutti i lanci osservati passavano il ROM
come URI SAF sotto un albero concesso: per questo ogni profilo `saf` ha `grant_read_uri_permission`
e due `uri_grants` (documento e albero). I permessi di scrittura non sono stati osservati e non
sono concessi.

## Cosa non è verificato

- WinNative (`winnative-boot`) e Winlator cmod (`winlator-shortcut`), giochi Windows da un exe,
  `verified: false`, `source: upstream`: non ancora provati su un dispositivo. `winnative-boot`
  avvia `XServerDisplayActivity` (componente esplicito, nuovo task) con `container_id` (intero, dal
  tag `pc_container`) e `boot_exe` (stringa, `{pc_winpath}`); `winlator-shortcut` la stessa activity
  di Winlator con `shortcut_path` (tag `pc_shortcut`, il `.desktop` scritto dal launcher) e
  `container_id`. Tutti e due sono `pc_client_only`. Da provare: `boot_exe` da un'app terza,
  percorsi con spazi, le unità se l'utente le ha cambiate, il formato del `.desktop`
  (`docs/spec/pc-games.md` §9).

- GameNative (`gamenative-custom-game`) e GameHub Lite (`gamehub-lite-local-2`), giochi Windows da un exe: i due
  profili vengono da ES-DE (`verified: true`) ma non sono ancora provati con i giochi che scrive la pipeline.
  Per GameNative `app_id` è l'id scelto da noi (§3.4 di `pc-games.md`) e `container_config` (`executablePath`
  dal tag `pc_exe_rel`, che la pipeline scrive sempre) è letto dal sorgente pubblico del client (`IntentLaunchManager`), non da
  ES-DE. Il lancio non legge il tag `exe`: GameNative sposta la cartella al primo avvio. Per GameHub `localGameId`
  è l'id che l'utente ha copiato. Da provare: `docs/spec/pc-games.md` §9.

- DroidDeck, giochi Windows da un exe (profilo `droiddeck-exe`, `verified: false`): `VIEW` con
  l'exe come URI `file://` dal tag `exe`, verso `FrontEndActivity`. DroidDeck avvia il gioco della
  sua libreria che contiene quel file, quindi la cartella deve stare nella sua memoria giochi
  scansionata (`pc_import`, `docs/spec/pc-games.md`). Non ancora provato su dispositivo: va
  verificato se accetta `file://` (e da un'altra app `content://`) e quando scansiona.

- DroidDeck (`com.droiddeck.launcher`, GPL-3.0): profilo `upstream` dalla versione 0.7.1. Action
  `com.droiddeck.launcher.LAUNCH_GAME` verso `FrontEndActivity`, extra `app_id` intero; senza
  `game_source` l'app assume Steam. Il gioco deve essere già nella libreria di DroidDeck. Non
  ancora provato su dispositivo.

- Moonlight (`com.limelight`, `com.limelight.noir`): ES-DE non ha Moonlight; il profilo `open-app`
  apre solo l'app (`verified: false`). Il lancio di un'app per nome (`moonlight_id`) va ancora
  scoperto su dispositivo.
- xCloud: nessun emulatore, nessun profilo.
- RetroArch Plus (`com.retroarch.plus`): pacchetto aggiunto da noi con la stessa activity delle altre
  build, `verified: false`.
- Fork di Yuzu/Citron/Sudachi: ES-DE non li elenca (Eden e Kenji-NX sì); non inventati.
- ES-DE usa `%INJECT%` (contenuto del file) per Steam, ScummVM, Vita3K: li abbiamo mappati sui tag
  Cocoon (`steamappid`, `localgameid`, `scummvm_id`, `vita_game_id`); `ps3_serial` e `ps4_id` sono
  chiavi nostre per i titoli PS3/PS4, non di Cocoon. Il significato esatto del valore (per ScummVM
  l'URI completo o l'id) è quello di ES-DE e va provato su dispositivo.
- Alcuni intent MAME4droid (Dragon, Oric) e idTech4A++ non sono convertiti (usano contenuti di file
  accanto al ROM).

## Codici di errore

`DbError`: `io`, `parse` (file, riga, colonna), `schema_mismatch`, `Invalid{code, subject}` con
`duplicate_emulator_id`, `duplicate_profile_id`, `bad_or_duplicate_platform_name`, `bad_extension`,
`bad_package`, `unknown_platform`, `unknown_flag`, `bad_template`, `rom_access_mismatch`,
`core_use_mismatch`, `no_core_for_platform`, `bad_id`, `unknown_preference_emulator`,
`unknown_preference_core`, `unknown_preference_platform`, `bad_release_source`.
`LaunchError`: `unknown_platform`, `unknown_emulator`, `unknown_profile`, `unknown_package`,
`profile_platform_mismatch`, `unknown_variable`, `bad_template`, `missing_variable`, `missing_tag`,
`invalid_integer`, `no_core`, `unknown_core`.

## Fixture

`fixtures/launch/expected.json`: casi (pacchetti installati + richiesta) → `Outcome` atteso
(`launch{intent, profile, by}` o `needs_choice{candidates}`), errori attesi, e la lista di
pacchetti del dispositivo di prova con emulatori rilevati e default proposti. Li legge il test
Rust e li leggerà Kotlin tramite la FFI.

## URI SAF dei ROM

Gli emulatori ricevono il ROM come documento SAF sotto la cartella concessa dall'utente
(`ACTION_OPEN_DOCUMENT_TREE`). Il core lo costruisce da solo (`zl_platforms::saf`), senza Android:

- id dell'albero = parte dopo `/tree/` dell'URI concesso, decodificata (`primary:Games`);
- id del documento = id dell'albero + `/` + percorso del file relativo alla cartella dell'albero
  (`primary:Games/Ps2/God of War (Europe, Australia) (En,Fr,De,Es,It).iso`);
- URI = `content://<autorità>/tree/<albero codificato>/document/<documento codificato>`.

La codifica è quella di `Uri.encode` di Android: byte UTF-8 come `%XX` maiuscoli, tranne lettere,
cifre e `_ - ! . ~ ' ( ) *`. Quindi `(` e `)` restano, mentre `,`, spazio, `[`, `:` e `/` interni
all'id diventano `%2C`, `%20`, `%5B`, `%3A`, `%2F`. La cartella dell'albero sul file system si
ricava dall'id (`primary:` è `/storage/emulated/0`, `ABCD-1234:` è `/storage/ABCD-1234`); se il
volume non è riconoscibile si usa il percorso della cartella radice salvata.
`{rom_uri}` è `file://` + percorso codificato; `{rom_provider}` non è ancora disponibile.
