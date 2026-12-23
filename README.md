# Nene Busy

Un gioco a schermo intero che tiene occupate le piccole mani: blocca mouse e tastiera finché non premi la tua combinazione di sblocco, mentre il cursore e il touchpad disegnano scie colorate e ogni tasto fa comparire pop colorati.

Funziona su **Windows**, **macOS** e **Linux** (Xorg). Tutto in locale, nessun dato esce dal PC.

## Scaricalo e installalo

Scarica l'ultima versione dalla pagina [Releases](https://github.com/federico-fabiani/keep-nene-busy/releases/latest).

### Windows
1. Scarica `Nene.Busy_x.y.z_x64-setup.exe` ed eseguilo: l'installer ti guida passo passo (licenza, cartella, collegamento sul desktop).
2. L'app non è firmata con un certificato commerciale, quindi SmartScreen può chiedere conferma: **Ulteriori informazioni → Esegui comunque**.
3. Dopo il primo avvio gli aggiornamenti si installano dall'app con un clic.

### macOS
1. Scarica il `.dmg` (versione universale, Intel e Apple Silicon) e trascina **Nene Busy** nella cartella **Applicazioni**.
2. L'app è firmata ad-hoc e non notarizzata da Apple: al primo avvio fai **clic destro → Apri** (oppure esegui `xattr -dr com.apple.quarantine "/Applications/Nene Busy.app"`).
3. Al primo blocco macOS chiede il permesso **Accessibilità** e **Monitoraggio input** in *Impostazioni di Sistema → Privacy e sicurezza*: attivali per Nene Busy e riprova. Dopo un aggiornamento macOS potrebbe chiedere di riattivarli. Se attivi **Reagisci ai suoni**, al primo blocco chiede anche il permesso **Microfono**.

### Linux (solo Xorg/X11)
- **AppImage**: `chmod +x Nene.Busy_x.y.z_amd64.AppImage` e avvialo. Gli aggiornamenti automatici funzionano solo con la AppImage.
- **Debian/Ubuntu**: `sudo apt install ./Nene.Busy_x.y.z_amd64.deb`
- **Fedora/RHEL**: `sudo dnf install ./Nene.Busy_x.y.z_x86_64.rpm`

Wayland non permette a un'app di bloccare mouse e tastiera a livello di sistema: usa una sessione **Xorg**. Su alcuni desktop lo screensaver del sistema può comunque attivarsi.

## In background: tray, avvio automatico e rilevamento manata (beta)

- **Tray**: chiudere la finestra non chiude l'app, la nasconde nell'area di notifica (vicino all'orologio su Windows/Linux, barra dei menu su macOS). Clic sinistro sull'icona: se il blocco è spento parte subito, se è già attivo riporta la finestra a schermo. Il menu dell'icona ha **Blocca ora**, **Mostra Nene Busy** ed **Esci**: per terminare davvero l'app usa **Esci**.
- **Scorciatoia globale**: `Ctrl + Alt + Shift + F12` (su macOS `⌘ + ⌥ + Shift + F12`) avvia il blocco da qualunque app, purché Nene Busy sia in esecuzione. Funziona solo da schermo sbloccato; se la combinazione è già occupata da un'altra app, la schermata iniziale lo segnala e resta l'icona nella tray.
- **Avvio automatico** (opzionale, interruttore nella schermata iniziale): all'accesso l'app parte in background con `--hidden`, senza aprire la finestra. La richiesta del blocco partita prima che l'interfaccia fosse pronta non va persa.
- **Rileva manata** (opzionale, **beta**, spento di default): un ascolto passivo dei tasti (non li blocca e non registra cosa scrivi) chiede il blocco quando riconosce una raffica di almeno 8 pressioni su almeno 5 tasti diversi in 600 ms, oppure almeno 6 tasti distinti premuti insieme. Ignora l'auto-repeat, non si attiva se Ctrl+Alt+Shift sono premuti (protegge l'uscita di emergenza), aspetta 8 secondi tra un rilevamento e l'altro e si spegne quando il blocco parte. Le soglie sono prudenti ma essendo in beta può sbagliare: attivalo solo se ti serve. Su macOS richiede gli stessi permessi del blocco e su Linux la libreria runtime `libXtst` (`libXtst6` su Debian/Ubuntu).

## Reazione ai suoni (opzionale)

Con **Reagisci ai suoni** (spento di default) mentre lo schermo è bloccato il microfono ascolta la stanza: musica e voci fanno comparire increspature sullo sfondo e fanno pulsare leggermente i disegni ambientali. Per ora ascolta solo il microfono, non l'audio del PC (quindi sente anche la musica riprodotta dalle casse). L'audio viene analizzato al volo per ricavare solo energia, bassi e voci: non viene registrato, salvato né inviato altrove, e il microfono si spegne allo sblocco. Il filtro anti-rumore è presente nel codice ma per ora è spento: rumori forti come TV o aspirapolvere possono far animare lo sfondo. Su Linux la cattura passa da ALSA (integrata con PulseAudio/PipeWire).

## Aggiornamenti

All'avvio (e solo all'avvio) l'app legge `latest.json` dalla release GitHub più recente. Se trova una versione nuova mostra un pop-up con le note e ti guida nell'installazione: **Installa ora** scarica, verifica la firma, installa e riavvia; in alternativa puoi aprire la pagina delle release e scaricarla a mano. Se sei offline o la verifica fallisce, il gioco parte normalmente.

## Comportamento e limiti

- Il clic sinistro fa pop, lo scorrimento del mouse cambia disegno, il clic destro cambia colore; la rotellina fa scorrere la scia.
- Su Windows vengono sospese anche le gesture del precision touchpad a 3 e 4 dita, con ripristino automatico allo sblocco o al riavvio.
- `Ctrl+Alt+Canc` su Windows, i tasti speciali gestiti dal firmware/utility del produttore (es. OSD volume/luminosità) e le gesture di sistema di macOS non sono intercettabili.
- Su macOS servono i permessi Accessibilità e Monitoraggio input.
- Il rilevamento manata usa hook globali solo finché è attivo e non ha effetto mentre lo schermo è bloccato; può comunque produrre falsi positivi o mancare una manata.
- La reazione ai suoni legge solo l'energia del microfono: può animarsi anche per rumori di casa o televisione e i falsi positivi sono estetici, non cambiano il blocco.

## Licenza e nome

Il codice è rilasciato con licenza [BSD-3-Clause](LICENSE): puoi usarlo, modificarlo, ridistribuirlo e installarlo liberamente, anche in versioni modificate.

Il nome **Nene Busy** e il logo dell'app restano di Federico Fabiani e non sono coperti dalla licenza: chi fa un fork deve cambiare nome e logo. Dettagli in [TRADEMARK.md](TRADEMARK.md).

## Sviluppo

Requisiti: Node 22+, Rust stable e i prerequisiti Tauri per il tuo sistema ([docs](https://v2.tauri.app/start/prerequisites/)); su Linux servono anche `libwebkit2gtk-4.1-dev`, `libxdo-dev`, `librsvg2-dev`, `patchelf`, `rpm` (a runtime `libXtst` per il rilevamento manata) e `libasound2-dev` per il microfono.

```bash
npm install
npm run tauri dev     # app in sviluppo
npm run lint          # oxlint
npm test              # vitest
npm run tauri build   # installer nella cartella src-tauri/target/.../bundle
```

### Come si pubblica una release

Il workflow [`.github/workflows/release.yml`](.github/workflows/release.yml) parte quando si pusha un tag `v*` (es. `v0.4.0`):

1. tre job della matrice compilano Windows (installer NSIS), macOS (app universale + DMG) e Linux (AppImage, deb, rpm) e caricano i file come **artifact** di GitHub;
2. il job `release` scarica gli artifact, rinomina i file per URL puliti, genera `latest.json` con le firme e pubblica tutto in una GitHub Release.

Servono due secret del repository: `TAURI_SIGNING_PRIVATE_KEY` (chiave privata minisign) e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Senza la stessa coppia di chiavi gli aggiornamenti automatici non vengono accettati.

Per fare una release: aggiorna la versione in `package.json`, `src/config.ts`, `src-tauri/Cargo.toml` e `src-tauri/tauri.conf.json`, poi `git tag vX.Y.Z && git push origin vX.Y.Z`.

### Struttura

- `src/` — interfaccia React: `setup/` (configurazione, registrazione combinazione e impostazioni tray/rilevamento/suoni), `playground/` (gioco su canvas, posizione dei pop e reazione ai suoni), `desktop.ts` (autostart, scorciatoia, rilevamento, microfono e preferenze), `preview.ts` (demo nel browser), `update.ts` e `UpdateDialog.tsx` (aggiornamenti).
- `src-tauri/src/` — backend Rust: `guard.rs` (hook Windows), `guard_macos.rs` (CGEventTap), `guard_linux.rs` (X11 grab), `touchpad.rs` (gesture precision touchpad), `chord.rs` (combinazioni), `input.rs` (eventi condivisi), `detect.rs` (rilevamento manata beta), `sound.rs` (analisi del microfono per la reazione ai suoni), `lib.rs` (tray, scorciatoia globale, autostart, single instance). `src-tauri/Info.plist` aggiunge il messaggio di permesso Microfono su macOS.
- `src-tauri/installer/` — template NSIS e immagini brandizzate di installer e DMG.
- `.github/workflows/release.yml` e `scripts/build-updater-manifest.mjs` — pipeline di release e generazione di `latest.json`.
