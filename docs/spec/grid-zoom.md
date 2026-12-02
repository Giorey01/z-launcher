# Zoom della griglia della Home

Specifica dello zoom (RF-23, RF-39). Scritta in parole nostre: da Cocoon si prende solo il
comportamento (zoom con pinch o con una scorciatoia del controller, un layout per livello).

## 1. Livelli

- Il livello è un numero da 1 (più vicino) a 5 (più lontano). Più è alto, più celle piccole.
- Il livello iniziale è 3: è la griglia di prima dello zoom (tre colonne di console, cinque di giochi).
- Le colonne di ogni livello stanno in `zl-config` (`grid_zoom.rs`, una tabella per le console, le
  cartelle e i widget, una per i giochi). Il core le dà all'app con `grid_columns(livello)`.
- Il livello è l'impostazione `grid_zoom_level`. Un database di prima, che ha solo
  `single_screen_rows`, lo legge come livello: lo stesso numero valeva come righe dello schermo
  singolo.

| Schermo | Cosa fa il livello |
| --- | --- |
| Doppio | Colonne del display con la griglia (l'hero non cambia). |
| Singolo | Righe della griglia, da 1 a 5 (con una sola riga, lo stile scelto); le colonne seguono la larghezza, come prima. |

## 2. Comandi

- **Pinch** (due dita) sulla Home: durante il gesto la griglia si scala di quanto si muovono le
  dita (fra i limiti di `PINCH_PREVIEW_RANGE`), senza rifare il layout; al rilascio il livello
  passa a quello più vicino e la griglia si ricompone una volta sola. Un livello ogni
  `PINCH_STEP_FACTOR` di variazione della distanza: dita che si allargano vanno più vicino,
  dita che si avvicinano vanno più lontano. Con una variazione piccola il livello non cambia.
  Il gesto non tocca tocco, pressione lunga e scorrimento a un dito.
- **R2** va più vicino di un livello, **L2** più lontano, solo sulla Home e con niente di aperto.
  L1 e R1 aprono i pannelli, la levetta destra scorre, X, Y, Start e Select hanno già il loro
  compito: L2 e R2 sono i tasti liberi.
- **Impostazioni**: la voce "Zoom della griglia" (la stessa che prima dava le righe).
- Suoni `grid_zoom_in` (verso un livello più vicino) e `grid_zoom_out`.
- Il focus resta sullo stesso elemento: dopo il cambio di colonne la Home lo riporta in vista.

## 3. Ordine salvato per livello

- L'ordine degli elementi della Home (cartelle, console e widget) si salva per livello come
  impostazione `home.layout.<livello>`: le chiavi degli elementi, una per riga.
- Applicando un ordine: le chiavi salvate che ci sono ancora vengono per prime, nell'ordine
  salvato; gli elementi nuovi vanno dopo, nell'ordine che la Home ha. Un livello senza ordine
  salvato segue l'ordine corrente.
- Non esiste ancora un modo di riordinare la Home (Edit Grid): il core e la Home applicano
  l'ordine, ma finché nessuno lo scrive ogni livello usa quello corrente. Gli spazi vuoti fra
  gli elementi sono fuori da questa spec.

## 4. Casi condivisi

`fixtures/grid-zoom/grid_zoom.json`: livello finale di un pinch (livello di partenza e scala) e
applicazione dell'ordine salvato. Li leggono i test Rust di `zl-core` e quelli Kotlin
attraverso la FFI.
