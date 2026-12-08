# Roadmap

Requisiti funzionali del launcher. **Rel.** è la release in cui il requisito deve essere chiuso:
**0.1** (prima release pubblica) o **1.0**. **Stato**: vuoto = da fare. Gli ID non si
rinumerano: un requisito spostato cambia area o release, non numero.

Le date non si fissano: si lavora nell'ordine delle fasi qui sotto e si esce quando una release è
chiusa. Una fase già avviata non blocca la successiva.

| Fase | Tema | Rel. |
| --- | --- | --- |
| 1 | Libreria e metadati | 0.1 |
| 2 | Home e controller | 0.1 |
| 3 | Temi e audio | 0.1 |
| 4 | Slot per i Pod; Pod integrati Achievements e Saves | 1.0 |
| 5 | Dual-screen, widget, Pod Media | 1.0 |
| 6 | Steam e PC | 1.0 |
| 7 | Pannelli, backup, sync | 1.0 |
| 8 | Overlay durante il gioco; Pod Registrazioni e Prestazioni | 1.0 |

Per chiudere la 0.1 resta la prova sul dispositivo di ciò che è segnato "non provato".

Il Pod Musica (RF-82…85) e un Pod Discord sono rimandati: non si cominciano prima della fase 8.

## Launcher

| ID | Area | Requisito | Rel. | Stato |
| --- | --- | --- | --- | --- |
| RF-01 | Libreria | Scansione delle cartelle per piattaforma, filtrata per estensione, su memoria interna, microSD e USB | 0.1 | Fatto su memoria interna (provato sul Thor); microSD e USB da provare |
| RF-02 | Libreria | Multi-disco (`.m3u`, una cartella per gioco, `(Disc N)`) raccolto in una sola voce | 0.1 | Fatto (`.m3u`, `.cue`/`.gdi`, `(Disc N)`, dischi nudi in una cartella) |
| RF-03 | Libreria | Rescan incrementale per data di modifica; i giochi spariti vengono segnalati, non cancellati | 0.1 | Parziale: rescan per impronta di percorso, dimensione e data; spariti segnalati e ripristinati; in Impostazioni → Libreria → Giochi mancanti l'elenco per console, con rimozione di uno, di tutti o attesa; non provato su dispositivo |
| RF-04 | Libreria | Lettura dei file tag `[tag] valore` (`.steamappid`, `.localgameid`, `.dpt`, `.moonlight`, `.xcloud`) | 0.1 | Fatto (le cinque estensioni, UTF-16, errori per riga) |
| RF-05 | Libreria | Hash delle ROM in background, anche dentro zip, 7z, RAR e CHD (per abbinare i metadati; l'hash di RetroAchievements è RF-53) | 0.1 | Fatto: CRC32, MD5 e SHA1 in background (file, zip, 7z, RAR, header CHD; anche senza header per NES, SNES, Lynx, 7800, FDS); RAR in puro Rust via `zl-archive` (RAR 1.3-7, solid, set a volumi dal primo volume), niente su disco; `.rar` accettato dove ci sono zip e 7z; mostrati nella scheda Info, in una sezione che si apre (per file, anche dentro gli archivi); non provato su dispositivo |
| RF-06 | Libreria | Elenco delle app Android installate, con categoria giochi | 0.1 | Fatto |
| RF-75 | Libreria | App Android che sono giochi di una console (recomp, port) nella cartella di quella console, avviate come app | 0.1 | Fatto: `.localgameid` in ogni console, "Sposta in una console" dal cassetto |
| RF-76 | Libreria | Update, DLC e secondi dump di un gioco Switch uniti al gioco base | 0.1 | Fatto (per title id; un add-on senza base resta un gioco) |
| RF-07 | Lancio | Database JSON di piattaforme, emulatori e profili di lancio, aggiornabile senza nuovo APK | 0.1 | Fatto |
| RF-08 | Lancio | Ordine di scelta dell'emulatore: gioco, poi sistema, poi estensione, poi chiedi | 0.1 | Fatto |
| RF-09 | Lancio | Variabili nei profili, come `{rom}`, `{core}` e `{tags.NOME}` | 0.1 | Fatto |
| RF-10 | Lancio | Rilevamento degli emulatori installati e proposta automatica nell'onboarding | 0.1 | Fatto |
| RF-11 | Lancio | Lancio di giochi PC con profili per GameNative, GameHub, Winlator e DroidDeck | 1.0 | Parziale: profili di tutti e quattro più WinNative, giochi Steam (file `.steamappid` con `[steamappid] <id>` nella cartella `steam/` di una cartella giochi, o scritti lì dall'importazione con la Web API o da quella dei giochi installati in DroidDeck, `pc-games.md` §3.7) e Windows (`windows/`, anche aggiunti da un exe, RF-94) in una sola cartella "PC"; DroidDeck provato sul Thor con i giochi Steam installati in lui (il lancio passa l'id e DroidDeck avvia l'exe) |
| RF-12 | Lancio | Gestore emulatori: segnala gli aggiornamenti e scarica le release ufficiali | 1.0 | Fatto nel codice: fonti ufficiali come dati in `emulators.json` (`release`: GitHub, Forgejo, indice di download; 12 emulatori, tutte provate sulla fonte viva), confronto delle versioni, ETag e cache, download con ripresa e SHA-256 quando la fonte lo dà, installazione con il PackageInstaller (conferma dell'utente, mai disinstalla), Impostazioni, Emulatori, Aggiornamenti con installa per quelli mancanti e controllo giornaliero opzionale su Wi-Fi (spento di default); non provato su dispositivo |
| RF-94 | Lancio | Giochi PC da un exe: "Aggiungi gioco" nella cartella "PC" (o un Pod) prepara la cartella per il client scelto e scrive il file del gioco in `windows/` (`docs/spec/pc-games.md`) | 1.0 | Fatto nel codice (passi 1-5 della spec): esame dell'exe e dell'intestazione PE, spostamento o copia verificati, client predefinito e per gioco. DroidDeck (cartella nella sua memoria giochi, avvio con `VIEW` sull'exe), WinNative (contenitore + exe col percorso Windows), Winlator cmod (collegamento `.desktop`), GameNative (`.gamenative` con id nostro), GameHub Lite (id incollato dall'utente). Selettore dell'exe col pad, Impostazioni → Giochi PC (client, memoria giochi, contenitori, copia invece di spostare, Shizuku), errori tradotti. `PodHost.addPcGame` (API 5, permesso `pc_games.add`). Shizuku per la memoria di serie di DroidDeck in `Android/data`. Non provato su dispositivo |
| RF-13 | Organizzazione | Smart Folders: Preferiti, Recenti, Più giocati, Mai giocati, Nuovi, App, Emulatori, Per piattaforma | 0.1 | Fatto (anche Più giocati, Nuovi, App, Emulatori) |
| RF-14 | Organizzazione | Simple Mode, con tutti i giochi nella Home | 0.1 | Fatto |
| RF-15 | Organizzazione | Cartelle manuali e lo stesso gioco in più cartelle | 0.1 | Fatto |
| RF-16 | Organizzazione | Ricerca e ordinamenti; selezione multipla con sposta e rimuovi | 0.1 | Fatto (ricerca fuzzy, cinque ordinamenti per cartella o globali, selezione multipla con sposta, togli, nascondi) |
| RF-17 | Organizzazione | Nascondi gioco, preferito, valutazione | 0.1 | Fatto |
| RF-18 | Metadati | Orchestratore con fonti in ordine scelto. 0.1: SteamGridDB, Steam Store, ES-DE e libretro-db (abbinamento offline dagli hash di RF-05). 1.0: IGDB, LaunchBox, HLTB | 0.1 | Fatto per la 0.1: orchestratore con ordine e interruttori per fonte, solo Wi-Fi; fonti ES-DE, Steam Store, libretro-db (dagli hash, ~80 piattaforme, niente descrizioni), SteamGridDB, ScreenScraper (hash, dimensione, nome file e sistema; serve l'account dell'utente e le credenziali sviluppatore date alla build, `docs/SCREENSCRAPER.md`). Switch senza account (titledb per title id del file, poi nome; ricerca del negozio Nintendo Europa per l'arte dei giochi che titledb non ha). GameTDB (Wii, GameCube, Wii U, DS, 3DS, PS3: ID letto dall'intestazione del disco, anche nei contenitori RVZ/WIA/GCZ/WBFS/CISO; sinossi prima in italiano). libretro-thumbnails (copertina da Named_Boxarts, screenshot da Named_Snaps e Named_Titles; per nome del catalogo libretro già abbinato, altrimenti dall'elenco della cartella). Altre fonti per la 1.0; non provato su dispositivo |
| RF-19 | Metadati | Tre modalità: solo mancanti, campi scelti, forza tutto | 0.1 | Fatto (solo mancanti, campi scelti, forza tutto; i campi protetti non si toccano mai); non provato su dispositivo |
| RF-20 | Metadati | Campi protetti: una modifica manuale non viene sovrascritta | 0.1 | Fatto: campi protetti nel core; dall'app si scrivono titolo, descrizione, valutazione e la scelta di copertina, hero e logo, e nessuna importazione o scraping li tocca; Y riporta il campo a quello scaricato; non provato su dispositivo |
| RF-21 | Metadati | Import dei media già scaricati da ES-DE | 0.1 | Fatto (media e `gamelist.xml`) |
| RF-22 | Metadati | Modifica di nome, descrizione e artwork, con scelta tra le alternative | 0.1 | Fatto: schermata Modifica (menu Y del gioco o tasto nella tab Info) con titolo e descrizione dalla tastiera del pad, e copertina, hero e logo scelti tra i file che il launcher ha (per l'hero anche screenshot e schermata del titolo), con la fonte di ognuno e "Automatica" per tornare alla scelta del launcher; un file scelto resta tra le alternative quando se ne sceglie un altro; non provato su dispositivo |
| RF-23 | Home | Griglia con zoom continuo e un layout salvato per ogni livello | 1.0 | Parziale: 5 livelli di zoom (colonne di console e di giochi per livello nel core, spec `docs/spec/grid-zoom.md`), pinch che scala la griglia e si aggancia al livello più vicino al rilascio, voce nelle Impostazioni (R2 e L2 ora saltano di pagina, RF-36); il livello sostituisce le righe dello schermo singolo; l'ordine di console, cartelle e widget è salvato per livello nel core ma la Home non ha ancora un modo per riordinarli, quindi ogni livello segue l'ordine corrente; Edit Grid con spazi vuoti no; non provato su dispositivo |
| RF-24 | Home | Page Mode con righe e colonne per pagina e frecce di scorrimento | 0.1 | Fatto (pagine fisse con le righe che stanno nello schermo, frecce e contatore; acceso di default); non provato su dispositivo |
| RF-25 | Home | Stili a riga singola: Standard, Carousel, Cover Flow | 0.1 | Fatto |
| RF-26 | Home | Riordino manuale (prendi e posa) | 0.1 | Fatto (nelle cartelle manuali) |
| RF-27 | Home | Dock in basso e cassetto delle app | 0.1 | Fatto (dock con pin da cassetto con Y) |
| RF-28 | Home | Ruolo di Home del sistema | 0.1 | Fatto (richiesta del ruolo nel setup; l'esito dipende dall'utente) |
| RF-29 | Home | Onboarding: permessi, cartelle, modalità, emulatori | 0.1 | Fatto |
| RF-30 | Scheda gioco | Tab Info: descrizione, screenshot, trailer, badge HLTB, scelta di emulatore e display | 0.1 | Fatto: descrizione, dati, ore, screenshot, trailer in streaming, emulatore per gioco, tempi di HowLongToBeat, schermo su cui parte il gioco (con due display accesi); non provato su dispositivo |
| RF-31 | Scheda gioco | Tab Activity: ore, sessioni, media, grafico settimanale | 0.1 | Fatto (totali, media, elenco, grafico delle ultime 12 settimane); non provato su dispositivo |
| RF-35 | Controller | Navigazione completa da D-Pad e stick, senza punti morti | 0.1 | Fatto (stick sinistro gestito dal launcher: soglie e ripetizione come il D-pad, in `zl-config`; stick destro che scorre i testi lunghi senza spostare il focus: descrizione nella tab Info, schermata Modifica, dettagli e dialoghi dei Pod, e i Pod che lo chiedono con `StickScrollTarget`; zona morta, velocità e curva in `zl-config`); da provare sul dispositivo |
| RF-36 | Controller | Mappa di default come Cocoon: A conferma, B indietro, Y menu dell'elemento, X scambia gli schermi sulla Home (ricerca nel cassetto, ordinamenti in una cartella), LB social, RB stato, Start menu Start, L2/R2 una pagina indietro/avanti | 0.1 | Fatto: A, B, Y, LB/RB tra le piattaforme, RB pannello stato, LB pannello social (RF-69); Start apre il menu Start (le Impostazioni sono una sua voce) e Select resta libero per la scorciatoia degli overlay (RF-88); X sulla Home scambia i due schermi (salva "Inverti ruoli dei display", niente su schermo singolo); L2/R2 saltano di una pagina nella stessa colonna sulla Home e nelle cartelle, con la paginazione a scatti o senza; Y menu su ogni elemento da verificare voce per voce |
| RF-37 | Controller | Glifi Nintendo, Xbox e PlayStation, automatici o manuali, e Corner Hints | 0.1 | Fatto (glifi Xbox, PlayStation e Nintendo disegnati da noi, scelti dal controller in uso o a mano; "Nintendo (conferma con A)" scambia A con B e X con Y); da provare con più controller |
| RF-38 | Controller | Remapping con profili per controller | 1.0 | Fatto: un profilo per controller (id USB, o il nome), assegnare un pulsante lo scambia con quello che aveva il ruolo, così nessuna funzione si perde; Impostazioni, Personalizzazione, Rimappa i pulsanti, con la pressione del tasto da usare; vale solo nel launcher; non provato su dispositivo |
| RF-39 | Controller | Tastiera, touch e pinch come alternative | 1.0 | Parziale: tastiera a schermo per il pad, Invio, touch, pinch sulla Home (zoom della griglia, RF-23); non provato su dispositivo |
| RF-40 | Sessioni | Tracciamento delle sessioni dall'uso delle app, al secondo, con pausa e ripresa | 0.1 | Fatto (eventi di `UsageStatsManager` se c'è il permesso, altrimenti stima dal lancio al ritorno); ore Steam importate a parte |
| RF-41 | Sessioni | Modifica manuale delle sessioni ed esclusione di un'app | 0.1 | Fatto |
| RF-43 | Sessioni | Now Playing sullo schermo secondario | 0.1 | Fatto (schermata Now Playing sull'altro display, con attenuazione) |
| RF-44 | Temi | Formato temi proprio e import dei temi Cocoon senza conversione manuale | 0.1 | Fatto (lettura del formato e import dalle cartelle di Cocoon) |
| RF-45 | Temi | Cinque layer componibili da pacchetti diversi; i file dell'utente hanno la precedenza | 0.1 | Fatto |
| RF-46 | Temi | Sfondi statici e animati (webp, png, gif, mp4), separati per schermo principale ed esterno | 0.1 | Fatto (immagini con Coil, video in loop muto); non provato su dispositivo |
| RF-47 | Temi | Superficie solida o in vetro, con parametri; ripiego dove la sfocatura non c'è | 0.1 | Fatto (sfocatura da API 31, tinta sotto) |
| RF-48 | Temi | Quattro stili di cursore con gradiente proprio; maschere e cornici delle icone per piattaforma | 0.1 | Fatto |
| RF-49 | Temi | Validatore con errori comprensibili | 0.1 | Parziale: validatore nel core e nella FFI; errori e avvisi leggibili (it/en) con file, percorso e riga nell'app (dopo l'importazione, nella lista temi e pacchetti, Y sulla voce); non provato su dispositivo |
| RF-51 | Audio | Effetti sonori a bassa latenza per le 22 azioni | 0.1 | Parziale: suoni propri sintetizzati per le 22 azioni, sostituibili dal tema, sul volume dei media; latenza misurabile nelle build debug (`adb logcat -s ZLatency`: ingresso, app, buffer audio e stima totale per ogni suono); misura sul dispositivo ancora da fare |
| RF-52 | Audio | Musica di sottofondo del launcher: playlist, per ora del giorno o spenta; jingle per gioco; sfumatura quando parte un gioco | 0.1 | Parziale: playlist in ordine o casuale, brano per ora del giorno, musica propria se il tema non ne ha, pausa quando parte un gioco; jingle per gioco o per console scelto dall'utente (menu Y del gioco, Jingle; suona all'apertura della scheda del gioco, volume jingle) e sfumatura della musica all'avvio e al ritorno (tempi in `zl-config`); i jingle nel tema non sono nel formato Cocoon documentato; non provato su dispositivo |
| RF-61 | Dual-screen | Schermo sopra con wallpaper, hero e logo del gioco selezionato | 0.1 | Fatto (hero, logo e sfondo esterno); non provato su dispositivo |
| RF-62 | Dual-screen | Docking automatico, sempre o mai; scambio rapido degli schermi; display preferito per gioco, cartella o app | 1.0 | Parziale: modalità schermo, inversione dei ruoli nelle impostazioni, docking esterno; display preferito per gioco e per console (menu Y, Schermo su cui parte; il gioco vince sulla console, poi l'impostazione); scambio rapido (non su X) e display per app del cassetto no |
| RF-63 | Dual-screen | Display esterno con fino a 5 righe | 1.0 | Parziale: da 1 a 5 righe solo nella modalità a schermo singolo; sul doppio schermo il livello di zoom (RF-23) cambia le colonne del display con la griglia |
| RF-77 | Dual-screen | Luminosità del secondo schermo indipendente dal primo | 0.1 | Fatto (20–100%, velo sullo schermo) |
| RF-64 | Widget | Orologio, Recenti, Ultimo giocato, Musica, Immagine, Log, Gioco casuale nella griglia | 1.0 | Parziale: Orologio, Ultimo giocato, Recenti, Gioco casuale, Oggi (il tempo del Log), Immagine (uno screenshot delle registrazioni) come tile all'inizio della griglia a cartelle della Home, scelti in Impostazioni, Personalizzazione, Widget della Home; Musica no (aspetta RF-82); non nella modalità semplice né nella riga singola; non provato su dispositivo |
| RF-65 | Widget | Host di AppWidget Android di terze parti | 1.0 |  |
| RF-67 | Steam e PC | Libreria Steam, ore e artwork con la Web API ufficiale | 1.0 | Fatto: giochi posseduti e ore importati con la chiave dell'utente; copertina, hero e logo della libreria di Steam dal suo host pubblico, con le stesse regole di riempimento delle altre fonti (SteamGridDB resta per quello che Steam non ha); non provato su dispositivo |
| RF-68 | Pannelli | Pannello rapido (R1, RB sui pad Xbox): la pillola di stato (R1, Wi-Fi, batteria, ora) in alto a destra si apre verso il basso in una scheda di circa il 40% della larghezza: interruttori tondi (Wi-Fi, Bluetooth, Non disturbare, doppio/singolo schermo, impostazioni), cursori di luminosità e volume, notifiche con icona, testo ed età | 1.0 | Fatto: R1 lo apre da Home e cassetto (nelle cartelle piattaforma R1 resta il cambio piattaforma) sullo schermo grande, o sulla griglia in schermo singolo; direzionale tra interruttori, cursori (sinistra/destra) e notifiche (A apre, X scarta), B o R1 chiude; Wi-Fi e Bluetooth aprono i pannelli di sistema |
| RF-69 | Pannelli | Pannello social (LB): amici Steam e Discord in sola lettura, conversazioni Android con risposta rapida | 1.0 | Parziale: amici Steam in sola lettura con la chiave dell'utente (chi gioca prima, poi chi è online; stato, gioco, avatar), aperti e chiusi con LB; Discord e conversazioni Android no |
| RF-71 | Sistema | Backup e ripristino di tutta la configurazione | 1.0 | Fatto (ZIP con manifest e SHA-256, ripristino verificato con copia di sicurezza e rimappatura dei percorsi, backup settimanale opzionale, segreti esclusi; vedi `spec/backup.md`); non provato su dispositivo |
| RF-72 | Sistema | Sync in LAN verso il PC di salvataggi, screenshot e backup | 1.0 |  |
| RF-74 | Sistema | Interfaccia in italiano e inglese | 0.1 | Fatto |
| RF-95 | Aspetto | Vetro come Cocoon: rifrazione, riflesso del bordo, vetro anche sulle tessere (righe oggi nascoste in `NOT_WIRED`) | 0.5 | Da fare |
| RF-96 | Aspetto | Cartelle a schermo intero invece che fluttuanti (Cocoon: "Fullscreen folders") | 0.5 | Da fare |
| RF-97 | Aspetto | Griglia a pagine distinte e "scorri le pagine dello schermo piccolo" (Cocoon: Grid) | 0.5 | Da fare |
| RF-98 | Aspetto | Velocità delle animazioni del logo e dell'hero (Cocoon: 50%) e animazione del logo "Reverse Zoom" | 0.5 | Da fare |
| RF-99 | Aspetto | Anteprima delle cartelle sullo schermo in alto: foto della console che fluttua e anno d'uscita; scelta "quali cartelle" (Cocoon: Folder Preview) | 0.5 | Parziale: foto di pubblico dominio di 31 console e della Steam Deck per le cartelle PC, anno da `platforms.json`; manca la scelta delle cartelle e le console senza foto |
| RF-100 | Aspetto | Esporta il tema in uso come ZIP (tema e pacchetti scelti per parte) che l'import riprende | 0.5 | Fatto: pagina del tema, "Esporta il tema in uso" (salvataggio col selettore di Android); ZIP con tema, pacchetti in uso e `zl-selection.json` (spec §8.2); l'import lo riconosce e sceglie di nuovo tema e pacchetti; non provato su dispositivo |
| RF-101 | Aspetto | Now playing come Cocoon: trasparenza e luminosità del titolo, sfumatura in basso, dimensione del titolo, sfondo dal wallpaper, pillole in alto, obiettivi | 0.5 | Da fare: oggi solo oscuramento, saturazione e attesa |
| RF-102 | Lancio | Versione nativa (recomp o port Android) nella voce del suo gioco: l'app archiviata sotto la console sparisce dalla griglia se c'è la ROM dello stesso gioco (title id Switch o titolo); il primo avvio chiede emulatore o versione nativa, il menu Y ha "Avvia con…" (`docs/spec/platforms.md`) | 0.5 | Fatto: core, FFI, menu Y e domanda al primo avvio; provato sul Thor con una ROM Switch e la sua recomp: una voce sola con "Avvia con…"; l'avvio dell'app da lì non ancora provato |

## Estensioni (contratto dei Pod)

Ciò che il launcher deve offrire perché le funzioni più grandi stiano nei Pod. Il contratto è in
`docs/spec/pods.md`.

| ID | Area | Requisito | Rel. | Stato |
| --- | --- | --- | --- | --- |
| RF-73 | Estensioni | Pod esterni: una build terza può aggiungere Pod che usano tema, suoni e libreria del launcher | 0.1 | Fatto: contratto v2 (`Pod`, `PodHost`, `PodSlot`), `PodLoader` dex dinamico, store, firma Ed25519, `pod-platform`, `zpod-template`; API 2 con archivi (zip, 7z, RAR), download con ripresa e HTTP; API 5 con `addPcGame` (RF-94) |
| RF-78 | Estensioni | Slot tab nella scheda del gioco: un Pod aggiunge una tab con il suo contenuto | 0.1 | Fatto (`GameTab`, API 3) |
| RF-79 | Estensioni | Slot badge: un Pod mostra un dato breve sulla scheda e sulla tile del gioco (per esempio "12/40") | 1.0 | Fatto: badge nella scheda e il primo sulla tile della griglia, letto una volta per ritorno in primo piano; non provato su dispositivo |
| RF-80 | Estensioni | Avviso del Pod con un suono del tema, anche al rientro da una sessione | 0.1 | Fatto (`PodHost.toast` con suono; `GameEnded` inviato al rientro) |
| RF-81 | Estensioni | Accesso dei Pod alle cartelle degli emulatori (dati e salvataggi), con il permesso dichiarato nel manifest. Agnostico: le posizioni stanno nel database degli emulatori (RF-07), con una cartella scelta dall'utente come ripiego; `Android/data` (Dolphin, Eden, Cemu, Vita3K, AetherSX2 sul Thor) attraverso Shizuku, opzionale; senza, l'emulatore è "non raggiungibile" | 1.0 | Fatto, da provare sul Thor |
| RF-82 | Estensioni | Servizio delle sessioni multimediali di Android: elenco dei lettori attivi, titolo, copertina, comandi | 1.0 |  |
| RF-83 | Estensioni | La musica del launcher cede il passo quando un Pod o un'altra app riproduce audio | 1.0 |  |
| RF-86 | Estensioni | Slot overlay (API 4): un Pod dichiara un pannello compatto e uno espanso da mostrare durante il gioco, senza sapere dove viene disegnato | 1.0 | Fatto nel codice: `PodSlot.Overlay`, `OverlaySession`, API_CURRENT 4 (i Pod API 1-3 si caricano ancora), contratto in `spec/pods.md`; Pod Log con overlay (tempo di sessione e gioco di oggi); non provato su dispositivo |
| RF-87 | Estensioni | Host degli overlay: sul doppio schermo i pannelli stanno sul display libero (dashboard durante il gioco); sullo schermo singolo in una bolla che si apre in un foglio sopra il gioco (permesso "mostra sopra altre app"). Un HUD dentro il gioco è per dopo | 1.0 | Fatto nel codice: `OverlayHost` con `SecondScreenSurface` (dashboard al posto dell'hero o di In riproduzione sul display libero), `FloatingSurface` (bolla e foglio `TYPE_APPLICATION_OVERLAY`, con permesso), ripiego sulla bolla per le piattaforme a doppio schermo (`uses_both_screens`), pagina Impostazioni Overlay (interruttore, per overlay attivo e posizione, riga del permesso); non provato su dispositivo |
| RF-88 | Estensioni | Apertura degli overlay mentre si gioca: tocco sul secondo schermo, riquadro nella tendina rapida, bolla; scorciatoia dal pad attraverso un servizio di accessibilità opzionale, attivato dall'utente | 1.0 | Fatto nel codice: tocco sul secondo schermo, riquadro nella tendina rapida, bolla, scorciatoia dal pad con un servizio di accessibilità opzionale (Select + R3 tenuti insieme, in `zl-config`; non consuma mai un tasto e non legge lo schermo; stato e accesso in Impostazioni, Overlay); combinazione scelta dall'utente no; non provato su dispositivo |
| RF-89 | Estensioni | Eventi di sessione per i Pod: `GameStarted` oltre a `GameEnded`, con gioco, emulatore e display | 1.0 | Fatto nel codice: `GameStarted(game, emulator, display)` e `GameEnded` arrivano anche agli host permanenti dei Pod con un overlay; non provato su dispositivo |

## Pod integrati

Pod pubblici che vivono in questa repo e usano lo stesso contratto dei Pod esterni.

| ID | Pod | Requisito | Rel. | Stato |
| --- | --- | --- | --- | --- |
| RF-32 | Achievements | Tab Achievements nella scheda del gioco (slot RF-78) | 1.0 | Fatto (Pod integrato `builtin.achievements`, tab nella scheda); non provato su dispositivo |
| RF-53 | Achievements | Hash compatibile con RetroAchievements per le piattaforme supportate | 1.0 | Fatto (rcheevos 11.6 vendorizzato; ROM e dischi anche dentro zip, 7z e RAR: la ROM si legge in memoria, un disco con cue, gdi o iso si scompatta in una cartella temporanea, fino a 2 GB; dischi CHD no); non provato su dispositivo |
| RF-54 | Achievements | Trofei, percentuale, Hardcore e Softcore; abbinamento manuale | 1.0 | Fatto (percentuale, punti, Hardcore e Softcore, abbinamento a mano); non provato su dispositivo |
| RF-55 | Achievements | Avviso con suono al rientro dalla sessione (RF-80) | 1.0 | Fatto (avviso con suono al rientro); non provato su dispositivo |
| RF-56 | Achievements | Achievement Steam dall'appid | 1.0 | Fatto (Steam Web API con la chiave dell'utente); non provato su dispositivo |
| RF-33 | Saves | Tab Saves nella scheda del gioco (slot RF-78) | 1.0 | Fatto, da provare sul Thor |
| RF-57 | Saves | Posizione dei salvataggi per emulatore, nei dati del Pod | 1.0 | Fatto, da provare sul Thor |
| RF-58 | Saves | Snapshot versionati con SHA-256, versioni fissate, snapshot a fine sessione | 1.0 | Fatto, da provare sul Thor |
| RF-59 | Saves | Ripristino sicuro (backup prima di sovrascrivere); import ed export ZIP o grezzi | 1.0 | Fatto, da provare sul Thor |
| RF-60 | Saves | Vault con vista per console; avviso per gli emulatori non raggiungibili | 1.0 | Fatto, da provare sul Thor |
| RF-84 | Media | Controllo di Spotify, YouTube Music e altri lettori dalle sessioni multimediali (RF-82): titolo, copertina, play, pausa, avanti | 1.0 |  |
| RF-85 | Media | Mini player nella barra della Home (slot `StatusWidget`) e widget Musica (RF-64) | 1.0 |  |
| RF-42 | Log | Pod Log: totali, calendario, classifica | 0.1 | Fatto (Pod integrato `builtin.log` con totali, classifica giochi e avvio) |
| RF-50 | Theme Hub | Theme Hub: catalogo da un indice su GitHub, anteprima, installazione, import ZIP | 0.1 | Da fare: il segnaposto `builtin.themehub` (elenco fisso, "Applica" senza effetto) è stato tolto; scelta e import dei temi stanno nelle Impostazioni (RF-44), un catalogo online andrà lì come "Scarica temi" |
| RF-66 | Registrazioni | Pod Registrazioni (era Picnic): raccoglie screenshot e video da `Pictures/Screenshots` e `Movies` e li assegna al gioco confrontando l'ora del file con le sessioni; galleria per gioco, console e data con filtri (screenshot, video, preferiti); anteprima col pad, video riprodotti dentro; sposta su un altro gioco, elimina, condividi, esporta; tab nella scheda del gioco; uno screenshot come hero o sfondo del gioco | 1.0 | Fatto: Pod integrato `builtin.captures`; il core raccoglie screenshot e video delle cartelle di Android (Pictures/Screenshots, DCIM/Screenshots, Movies) e li assegna al gioco della sessione più vicina (tolleranza in `zl-config`), la scelta dell'utente resta; tab nella scheda con filtri (tutto, screenshot, video, segnati), anteprima, video riprodotti dentro, segna, elimina con conferma, usa come sfondo del gioco; galleria dal menu Start raggruppata per gioco, console o giorno, con gli stessi filtri; sposta su un altro gioco o su nessuno, condividi (foglio di condivisione di Android), salva una copia; l'origine della cattura (sistema o launcher) arriva con RF-90; non provato su dispositivo |
| RF-90 | Registrazioni | Cattura dal launcher: screenshot e registrazione dello schermo (con audio del gioco dove Android lo permette) dall'overlay, attraverso la cattura dello schermo di Android, con il consenso a ogni registrazione; assegnata con certezza al gioco in corso | 1.0 |  |
| RF-91 | Prestazioni | Pod Prestazioni: registra, solo se l'utente lo chiede per un gioco o una sessione, i valori che il sistema espone; senza Shizuku solo batteria (corrente, tensione, consumo, temperatura), RAM, frequenze CPU e margine termico di Android; FPS e tempi dei frame, carico CPU, carico e frequenza GPU e temperature da `/sys` con Shizuku; ultime 20 sessioni per gioco, fuori dal backup (`docs/spec/perf.md`) | 1.0 | Parziale: core (`zl-perf`, tabelle, servizio, FFI) e raccolta Kotlin (campionatore su un thread a bassa priorità, blocchi al core, servizio Shizuku `perf` separato che legge `/proc`, `/sys` e SurfaceFlinger via binder con ripiego `dumpsys`, servizio in primo piano `specialUse`, avvio e fine agganciati alla sessione di gioco, "sempre per questo gioco" e "solo questa sessione"); Pod `builtin.perf` con la vista dal vivo; ultimi tempi dei frame in memoria (anello da 300, mai nel database) e conteggio degli scatti per campione e sessione (blob versione 2, migrazione 25); sezione nelle impostazioni dei Pod per intervallo e livello; non provato su dispositivo |
| RF-92 | Prestazioni | Curva per sessione nella scheda del gioco: grafico nel tempo, media, 1% low, picchi; confronto tra sessioni | 1.0 | Fatto (da provare su dispositivo): tab `PodSlot.GameTab` nella scheda del gioco con elenco delle registrazioni (data, durata, FPS medio, 1% low, scatti), grafico degli FPS e del frame più lento nel tempo con i campioni a scatti evidenziati, confronto tra due registrazioni (`perf_compare`, meglio o peggio per statistica) e interruttore "registra ogni volta" |
| RF-93 | Prestazioni | Overlay delle prestazioni dal vivo (compatto: FPS e temperatura; espanso: tutti i valori) | 1.0 | Fatto (da provare su dispositivo): overlay `builtin.perf:live` con quattro livelli come SteamOS (solo FPS; FPS e grafico dei tempi dei frame con gli scatti evidenziati; in più CPU, GPU e temperature; tutto con batteria, RAM, margine termico, 1% low e scatti), livello salvato dal core e cambiabile dall'overlay e dalle impostazioni; bolla e foglio sopra il gioco in piccolo, dashboard del secondo schermo più grande; un valore assente è "--" con il motivo (serve Shizuku, non leggibile) e lo stato di Shizuku; pulsante per registrare la sessione |

## Fuori dal launcher

Funzioni lasciate ai Pod esterni; il launcher fornisce solo gli slot.

| ID | Area | Requisito | Stato |
| --- | --- | --- | --- |
| RF-34 | Mod | Tab Mods nella scheda del gioco (slot RF-78) | Da un Pod esterno |
| RF-70 | Mod | Mod da GameBanana e cartelle mod degli emulatori; attiva o disattiva; conflitti | Da un Pod esterno |

## Requisiti non funzionali

- Avvio a freddo della Home sotto 1 s su Snapdragon 865; navigazione a 60 fps.
- Scansione di 5000 ROM sotto 10 s; rescan incrementale sotto 2 s.
- Suono di navigazione con latenza sotto 50 ms.
- Nessun servizio in primo piano mentre si gioca; sessioni ricostruite dagli eventi di sistema.
- Android 10 (API 29) o superiore, arm64; effetti in vetro pieni da API 33.
- Nessuna telemetria; chiavi API nel Keystore; tutto offline tranne scraping e servizi online.
- "Accesso a tutti i file" come modalità principale, SAF come ripiego.
- Legge e scrive formati aperti: temi Cocoon, media ES-DE, `.dpt` di Daijishō, `.m3u`.
- Distribuzione: APK firmato su GitHub Releases e Obtainium; F-Droid.
