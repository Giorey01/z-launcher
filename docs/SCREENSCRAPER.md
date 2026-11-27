# ScreenScraper: credenziali e funzionamento

ScreenScraper (screenscraper.fr) è una fonte dell'orchestratore dei metadati (RF-18). Per usarla
servono **due coppie di credenziali**, e solo una sta nell'app dell'utente.

| Credenziali | Chi le ha | Dove stanno |
| --- | --- | --- |
| Sviluppatore: `devid`, `devpassword`, `softname` | Chi compila l'app (maintainer) | Mai nella repo. Si danno alla build, finiscono in `BuildConfig` e da lì al core, solo in memoria |
| Utente: nome e password del suo account | Ogni utente, gratuito su screenscraper.fr | Nel Keystore di Android, come la chiave di SteamGridDB. Il database non le vede mai |

L'account dell'utente decide la quota giornaliera di richieste e i thread consentiti; le
credenziali sviluppatore identificano l'applicazione. Senza le seconde la fonte non può parlare
con il servizio.

## Come dare le credenziali sviluppatore alla build

Si chiedono a ScreenScraper (forum o Discord del sito) come sviluppatore di un'applicazione.
Poi, a scelta:

1. **Proprietà Gradle**, nel file `~/.gradle/gradle.properties` (fuori dalla repo):

   ```properties
   zl.screenscraper.devid=...
   zl.screenscraper.devpassword=...
   zl.screenscraper.softname=ZLauncher
   ```

2. **Variabili d'ambiente** (utili in CI, come segreti del job):

   ```bash
   export ZL_SS_DEVID=... ZL_SS_DEVPASSWORD=... ZL_SS_SOFTNAME=ZLauncher
   ```

`softname` è facoltativo: se manca vale `ZLauncher`. Le tre voci diventano i campi `SS_DEVID`,
`SS_DEVPASSWORD` e `SS_SOFTNAME` di `BuildConfig` (`android/app/build.gradle.kts`) e
`CoreProvider` le passa al core all'avvio con `setScreenscraperDeveloper`.

Attenzione: i valori di `BuildConfig` finiscono nell'APK e chi lo scompatta può leggerli. È il
prezzo di ogni credenziale sviluppatore distribuita in un'app; per questo ScreenScraper le lega
all'applicazione e non all'utente. Non sono quindi un segreto forte, ma restano fuori dalla repo
pubblica e dalla sua storia.

**Senza credenziali** la build funziona lo stesso: il core riporta la fonte come
`SourceStatus::Unavailable` (nessuna richiesta di rete), la pagina Metadata mostra «Non
disponibile in questa versione» e il dialogo dell'account non si apre. Nessuna voce finta.

## Come lavora la fonte

- **Abbinamento.** Per ogni gioco la richiesta (`jeuInfos.php`) porta CRC32, MD5, SHA1 e
  dimensione presi da `rom_hashes` quando ci sono, più il nome del file (`romnom`) e il sistema
  (`systemeid`). Se il file ha un header e nulla corrisponde, si riprova una volta con gli hash
  senza header. Senza hash si chiede solo con nome e sistema, e solo se la piattaforma è nella
  tabella.
- **Sistemi.** La tabella piattaforma → `systemeid` sta accanto al parser
  (`crates/zl-meta/src/sources/screenscraper/systems.rs`). Una piattaforma assente si cerca solo
  per hash. I numeri vanno verificati con `systemesListe.php` quando si aggiunge una piattaforma.
- **Campi.** Titolo, descrizione (lingua dell'app, poi inglese, poi qualsiasi), data, sviluppatore,
  editore, generi (nella lingua dell'app), giocatori, voto (da /20 a /5). Media: `box-2D` come
  copertina, `wheel` come logo, `fanart` come hero, fino a tre `ss` come screenshot (solo se il
  gioco non ne ha). Si scrive solo ciò che la politica della corsa consente: i campi
  modificati dall'utente e quelli già scritti da una fonte con priorità più alta restano.
- **Quota e thread.** La corsa è sequenziale (un thread) con una pausa tra le richieste
  (`zl-config`, `screenscraper::PAUSE_MS`). Se la risposta dice che le richieste del giorno sono
  finite (`ssuser.requeststoday` ≥ `maxrequestsperday`, oppure HTTP 430/431) la corsa si ferma con
  `SourceStatus::QuotaReached` e il giorno viene ricordato (`screenscraper.quota_day` nelle
  impostazioni): fino al giorno dopo (UTC) nessuna richiesta. Un account rifiutato dà
  `KeyRefused`, uno sviluppatore rifiutato o il servizio chiuso `Unavailable`.
- **Memoria.** La risposta per gioco (trovato / non trovato) va in `meta_lookups`; non si richiede
  finché i file non vengono rihashati, a meno che la corsa dell'utente sia in modalità «forza».
- **Rete.** Passa da `zl-net`, che ritenta con backoff le risposte 429 e 5xx. I media si scaricano
  solo da indirizzi HTTPS su `screenscraper.fr`.

## Il formato delle risposte

I fatti del formato (struttura di `response.jeu` e `response.ssuser`, numeri scritti come
stringhe, elenchi `{ region | langue, text }`, voto su 20, errori come frasi francesi spesso con
HTTP 200) stanno in cima a `parse.rs`. Le fixture scritte a mano sono in
`fixtures/screenscraper/` e `cases.json` elenca per ognuna lo stato HTTP e l'esito atteso.
