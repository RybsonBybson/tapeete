# MP4 Wallpaper Engine

Lekki silnik tapet wideo dla Windows zbudowany w **Tauri v2** (Rust + React + TypeScript). Odtwarza Twoje własne pliki `.mp4` za ikonami pulpitu — bez ffmpeg, bez Electrona, bez telemetrii.

> Interfejs aplikacji jest po angielsku (spójny z shadcn/ui i OreoUI Doodle Icons), a dokumentacja i workflow — po polsku.

---

## Najważniejsze cechy

- **Tylko MP4** — import przez wybór pliku lub drag & drop (również wiele plików naraz).
- **Natychmiastowy podgląd** — pierwsza klatka wideo (`t = 0`) jest wyciągana natywnie przez **Windows Media Foundation** (`IMFSourceReader` → RGB32 → JPEG ~88%) i od razu ustawiana jako statyczna tapeta Windows (`SystemParametersInfoW`), zanim wystartuje wideo.
- **Odtwarzanie za ikonami pulpitu** — bezramkowe okno (`WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`) osadzone w warstwie `WorkerW`/`Progman` przez `MFPlay` (`IMFPMediaPlayer`, sprzętowe dekodowanie przez EVR). Ikony, pasek zadań i okna działają normalnie.
- **Zero ffmpeg** — zarówno ekstrakcja pierwszej klatki, jak i odtwarzanie korzystają wyłącznie z natywnego Media Foundation. Brak sidecara w `src-tauri/binaries/`.
- **Multi-monitor** — wybór: monitor główny, wszystkie monitory albo konkretny monitor (`monitor:\\.\DISPLAYn`).
- **Auto-pauza** — pełny ekran/gry (`SHQueryUserNotificationState` + geometria okna na pierwszym planie), blokada sesji i wyłączony ekran (`WM_WTSSESSION_CHANGE` + `WM_POWERBROADCAST`), zasilanie z baterii (`GetSystemPowerStatus`). Po powrocie odtwarzanie wznawia się samo.
- **Ikona w zasobniku** — zamknięcie okna ukrywa je do trayu i zwalnia pamięć widoku; menu: Open, Pause/Resume, Next wallpaper, Settings, Quit.
- **Autostart i start ukryty** — przez `tauri-plugin-autostart` (wpis w rejestrze Windows) oraz opcję „Start minimized to tray”.
- **Jeden egzemplarz aplikacji** — `tauri-plugin-single-instance`.
- **Zero bloatu** — biblioteka w UI używa wyłącznie statycznych miniatur `preview.jpg` (`loading="lazy"`, `decoding="async"`), nigdy znacznika `<video>`.
- **Wygląd** — odręczny styl spójny z logo `images/tapeete.png` (monitor narysowany grubą kreską), płaskie kolory bez gradientów: baza `#0F1013`, powierzchnie `#17181D`, obramowania `#2A2C34`, kobalt `#4276C4`, zieleń `#289443`, magenta `#B5348E`, rdza `#C45C43`; logo odwzorowane inline w `Logo.tsx` (dziedziczy `currentColor`), ikony **OreoUI Doodle Icons** (MIT) + kilka własnych stroke'ów w tym samym stylu (pause, battery, volume, volume-x, restore).
- **Minimalistyczne ustawienia** — cztery zwarte sekcje (Playback, Display, Auto-pause, Startup): krótkie etykiety, przełączniki i pigułki zamiast rozbudowanych opisów; wszystko zapisuje się natychmiast.

---

## Jak to działa

### Przepływ importu

1. Wybierasz plik `.mp4` (dialog) lub upuszczasz go na okno.
2. Plik jest kopiowany do biblioteki: `%APPDATA%\com.tapeete.wallpaper\library\<uuid>\video.mp4`.
3. Media Foundation dekoduje klatkę `t = 0` i zapisuje `preview.jpg` (jakość 88) obok wideo; przy niepowodzeniu powstaje płaski placeholder. Zapisywany jest `meta.json` (tytuł, rozdzielczość, czas, źródłowe FPS, rozmiar).
4. `preview.jpg` **natychmiast** staje się tapetą pulpitu przez `SystemParametersInfoW(SPI_SETDESKWALLPAPER, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE)`.
5. Silnik wideo startuje odtwarzanie w pętli za ikonami (koniec klipu wykrywany przez `GetState() == MFP_MEDIAPLAYER_STATE_STOPPED` → `SetPosition(0)` → `Play()`).

Przy imporcie wielu plików wszystkie trafiają do biblioteki, a ostatni z nich zostaje uruchomiony na żywo.

### Auto-pauza — co jest czym

| Stan | Źródło sygnału | Efekt |
| --- | --- | --- |
| Pełny ekran / gra / prezentacja | `SHQueryUserNotificationState` + `GetForegroundWindow` + `GetWindowRect` | pauza (opcja `pauseOnFullscreen`) |
| Blokada sesji / wylogowanie | `WM_WTSSESSION_CHANGE` (`WTSRegisterSessionNotification`) | pauza (opcja `pauseOnLock`) |
| Ekran wyłączony / wygaszony | `WM_POWERBROADCAST` + `GUID_CONSOLE_DISPLAY_STATE` | pauza (opcja `pauseOnLock`) |
| Uśpienie komputera | `PBT_APMSUSPEND` / `PBT_APMRESUMEAUTOMATIC` | pauza (opcja `pauseOnLock`) |
| Zasilanie z baterii | `GetSystemPowerStatus` + `GUID_ACDC_POWER_SOURCE` | pauza (opcja `pauseOnBattery`, domyślnie wyłączona) |
| Pauza ręczna | przycisk Pause / tray | `userPaused`, wznawiana ręcznie |

### Pliki danych

```
%APPDATA%\com.tapeete.wallpaper\
├─ config.json
└─ library\
   └─ <uuid>\
      ├─ video.mp4
      ├─ preview.jpg
      └─ meta.json
```

Domyślna konfiguracja (`config.json`): `fps: 60`, `muted: true`, `volume: 60`, `monitor: "primary"`, `pauseOnFullscreen: true`, `pauseOnLock: true`, `pauseOnBattery: false`, `autostart: false`, `startMinimized: false`, `lastWallpaper: null`.

### ⚠️ Szczera uwaga o limicie FPS

Wybór **24 / 30 / 60 FPS** w ustawieniach jest w pełni działającym ustawieniem konfiguracji: jest zapisywany w `config.json`, wysyłany do silnika wideo (`update_options`), uwzględniany w statusie (`WallpaperStatus.fps`) i widoczny w UI. **Nie jest jednak twardym limitem klatek** — użyty do odtwarzania `IMFPMediaPlayer` (MFPlay + EVR) nie udostępnia API do ograniczania liczby prezentowanych klatek, więc wideo odtwarza się z natywnym rytmem źródła (frame pacing). Twarde 24/30/60 FPS wymagałoby własnego prezentera EVR/D3D11 z kontrolą czasu prezentacji (np. kolejkowanie próbek i `IMFVideoSampleAllocator`/`IMFPresentationClock`). Nie udajemy, że tego robimy. Działające naprawdę są: wyciszenie, głośność, pauza automatyczna, wybór monitorów, autostart.

---

## Struktura projektu

```
tapeete/
├─ .github/
│  └─ workflows/
│     └─ windows-release.yml        # CI: build NSIS + GitHub Release (nightly-<sha> + latest-windows)
├─ images/                          # logo PNG (odręczny monitor) + ikony aplikacji, weryfikowane w CI
├─ public/
│  └─ logo.svg                      # favicon (kobaltowy kafelek + odręczny monitor)
├─ src/
│  ├─ App.tsx                       # stan, import, drag&drop, zdarzenia, dialogi
│  ├─ main.tsx
│  ├─ index.css                     # tokeny, płaskie tło, scrollbar
│  ├─ lib/
│  │  ├─ api.ts                     # wrappery invoke/listen/convertFileSrc
│  │  ├─ types.ts                   # typy TS 1:1 z modelami Rust (camelCase)
│  │  └─ utils.ts                   # formatowanie, etykiety statusów, cn()
│  └─ components/
│     ├─ Doodle.tsx                 # Icon: OreoUI DoodleIcon + własne stroke'i
│     ├─ Logo.tsx                   # logo inline (dziedziczy currentColor)
│     ├─ Titlebar.tsx               # pasek tytułu + status pills + przyciski okna
│     ├─ Hero.tsx                   # empty-state z CTA „Import MP4”
│     ├─ FeatureCards.tsx           # 3 karty cech
│     ├─ LibraryGrid.tsx            # nagłówek biblioteki + panel „On your desktop now”
│     ├─ WallpaperCard.tsx          # kafel z preview.jpg (bez <video>)
│     ├─ SettingsSheet.tsx          # panel ustawień (Radix Sheet + ScrollArea)
│     ├─ AboutDialog.tsx            # okno About
│     ├─ DeleteDialog.tsx           # potwierdzenie usunięcia
│     ├─ Footer.tsx                 # wersja + „Offline • Zero telemetry”
│     ├─ DropOverlay.tsx            # nakładka drag & drop
│     └─ ui/                        # shadcn/ui (ręcznie dopasowane):
│        button, card, badge, dialog, sheet, slider, switch,
│        scroll-area, separator, sonner
├─ src-tauri/
│  ├─ Cargo.toml                    # zależności Rust (windows 0.62, tauri 2, MF)
│  ├─ build.rs
│  ├─ tauri.conf.json               # okno, assetProtocol ($APPDATA/**), NSIS currentUser
│  ├─ capabilities/default.json     # uprawnienia okna/dialogu
│  ├─ icons/                        # ikony aplikacji + tray.png
│  └─ src/
│     ├─ main.rs / lib.rs           # setup, pluginy, tray, watcher, close→hide
│     ├─ config.rs                  # AppConfig (load/save/sanitize)
│     ├─ models.rs                  # WallpaperItem, WallpaperStatus, EnvState, flagi AUTO_*
│     ├─ state.rs                   # AppState + apply_auto_pauses()
│     ├─ media.rs                   # OnceLock MFStartup, COM, wide strings
│     ├─ monitors.rs                # EnumDisplayMonitors → MonitorInfo, targety
│     ├─ thumbnail.rs               # SourceReader → RGB32 → preview.jpg + placeholder
│     ├─ library.rs                 # meta.json CRUD, cleanup_stale
│     ├─ desktop.rs                 # SPI_SETDESKWALLPAPER
│     ├─ wallpaper.rs               # wątek MFPlay, WorkerW, pętla, pauzy, status events
│     ├─ watcher.rs                 # WTS, power broadcast, timer 1200 ms (fullscreen/battery)
│     ├─ tray.rs                    # ikona w zasobniku + menu
│     ├─ actions.rs                 # apply_id / import_file / apply_next
│     └─ commands.rs                # komendy Tauri (get_library, import_mp4, ...)
├─ index.html
├─ package.json / pnpm-lock.yaml / package-lock.json
├─ tailwind.config.js
├─ postcss.config.js
├─ components.json
├─ vite.config.ts
├─ tsconfig.json / tsconfig.node.json
└─ README.md
```

### Komendy Tauri (Rust ↔ UI)

`get_library`, `import_mp4(path, apply)`, `remove_wallpaper(id)`, `apply_wallpaper(id)`, `stop_wallpaper`, `pause_wallpaper`, `resume_wallpaper`, `toggle_wallpaper`, `apply_next`, `get_config`, `update_config(config)`, `get_status`, `get_app_info`, `list_monitors`, `open_library_folder`.

Zdarzenia backend → frontend: `wallpaper://status` (pełny `WallpaperStatus`) oraz `ui://open-settings` (kliknięcie „Settings” w trayu).

---

## Wymagania

- Windows 10/11 x64 z **WebView2 Runtime** (jest w Windows 11; na Windows 10 instalator może go dociągnąć).
- Node.js 20+ (testowane na Node 25) + npm lub pnpm 9.
- Rust stable (`x86_64-pc-windows-msvc`) + Visual Studio Build Tools („Desktop development with C++”).
- Do pełnego builda NSIS: Tauri CLI pobiera narzędzia NSIS automatycznie.

## Komendy deweloperskie i build

```powershell
# 1. Zależności frontendu
npm install
# lub: pnpm install

# 2. Sam frontend w przeglądarce (bez natywnego API Tauri — tryb podglądu UI)
npm run dev

# 3. Aplikacja desktopowa w trybie dev (Vite + Rust, hot reload)
npm run tauri dev

# 4. Type-check + produkcyjny build frontendu (dist/)
npm run build

# 5. Produkcyjny build aplikacji + instalator NSIS (.exe, per-user)
npm run tauri build -- --bundles nsis
# pnpm: pnpm tauri build --bundles nsis
# (nie używaj `pnpm run tauri -- build ...` — pnpm przekazuje `--` dosłownie do CLI)

# 6. Szybka kontrola kompilacji Rust
cd src-tauri
cargo check
```

Odpowiedniki pnpm dla kroków 2–4: `pnpm dev`, `pnpm tauri dev`, `pnpm build`.

Wynik builda NSIS:

```
src-tauri\target\release\bundle\nsis\MP4 Wallpaper Engine_0.1.0_x64-setup.exe
```

Plik wykonywalny bez instalatora: `src-tauri\target\release\tapeete.exe`.

### CI / GitHub Actions

Workflow `.github/workflows/windows-release.yml` uruchamia się przy `push` na `main` oraz ręcznie (`workflow_dispatch`). Na `windows-latest`:

1. instaluje pnpm 9, Node 22 (cache pnpm), Rust stable-msvc (cache Cargo przez `Swatinem/rust-cache`),
2. weryfikuje komplet plików w `images/`,
3. sprawdza, że moduły natywnego Media Foundation istnieją (i że nie jest potrzebny sidecar ffmpeg),
4. `pnpm install --frozen-lockfile`, `pnpm build`, `pnpm tauri build --bundles nsis`,
5. kopiuje instalator `.exe` + sumę SHA-256 do katalogu `release/`,
6. publikuje **GitHub Release** z unikalnym tagiem `nightly-<sha>` (prerelease) i załączonym instalatorem,
7. przesuwa ruchomy tag `latest-windows` na bieżący commit (dla `main`).

Wymagane uprawnienie `contents: write` jest ustawione w workflow; używany jest `GITHUB_TOKEN`.

---

## Checklista testów na Windows

Krótka lista rzeczy do sprawdzenia po `npm run tauri dev` / na zainstalowanym `.exe`:

- [ ] **Import przez przycisk** — „Import MP4” otwiera dialog z filtrem `.mp4`; po wyborze plik pojawia się w bibliotece z miniaturą pierwszej klatki.
- [ ] **Natychmiastowa tapeta** — w momencie importu tapeta pulpitu zmienia się na `preview.jpg`, a chwilę później zaczyna się odtwarzanie wideo.
- [ ] **Ikony i okna** — ikony pulpitu są klikalne, okna rysują się nad wideo, kliknięcia w pulpit nie trafiają do okna wideo; brak migotania przy odświeżaniu pulpitu.
- [ ] **Drag & drop** — upuszczenie jednego `.mp4` (start od razu), kilku `.mp4` (ostatni startuje, reszta w bibliotece) oraz pliku `.txt`/`.mkv` (czytelny komunikat, plik pomijany); nakładka „Drop MP4 to go live” znika po opuszczeniu okna.
- [ ] **Multi-monitor** — w Settings → Display: „Primary display”, „All displays” i konkretny monitor; zmiana celu przebudowuje wideo na wskazanych ekranach.
- [ ] **Pętla** — po zakończeniu klipu wideo startuje ponownie od początku (bez zatrzymania na czarnym tle).
- [ ] **Pauza ręczna** — Pause/Resume w panelu „On your desktop now” i w trayu; status w topbarze: `Live` / `Paused by you`.
- [ ] **Auto-pauza** — uruchom grę/wideo pełnoekranowe → status `Paused · Fullscreen app`; wyjdź → `Live`. Zablokuj sesję (`Win+L`) → pauza; odblokuj → powrót. Wyłącz/wygasz ekran → pauza. Włącz „Pause on battery”, odłącz zasilanie → `Paused · On battery`.
- [ ] **Mute / Volume** — domyślnie wyciszone; po wyłączeniu „Muted” suwak głośności działa natychmiast, a wartość zapisuje się w `config.json`.
- [ ] **FPS** — wybór 24/30/60 zapisuje się w `config.json` i jest widoczny w statusie/UI (pamiętaj o zastrzeżeniu o braku twardego limitu klatek opisanym wyżej).
- [ ] **Tray** — zamknięcie okna chowa je do zasobnika (aplikacja dalej gra); menu: Open, Pause/Resume, Next wallpaper, Settings (otwiera okno + panel ustawień), Quit (kończy proces i odtwarzanie). Lewy klik na ikonę przywraca okno.
- [ ] **Autostart** — włączenie „Launch at sign-in” dodaje wpis w rejestrze (`HKCU\...\Run`), wyłączenie go usuwa; „Start minimized to tray” powoduje start bez pokazywania okna.
- [ ] **Wznowienie ostatniej tapety** — po restarcie aplikacja wznawia `lastWallpaper` (status `Live`).
- [ ] **Usuwanie** — kosz na kaflu: dialog potwierdzenia → katalog `<uuid>` znika z `%APPDATA%\com.tapeete.wallpaper\library`, a jeśli usunięto aktywną tapetę, startuje następna z biblioteki; po usunięciu ostatniej wraca empty-state Hero.
- [ ] **Zasoby** — w Menedżerze zadań: brak procesu ffmpeg, niskie użycie CPU przy odtwarzaniu 1080p (zależne od dekodera sprzętowego), pamięć aplikacji w rozsądnych granicach (WebView2 utrzymuje współdzielony proces runtime). Po zamknięciu okna do trayu widok jest ukrywany i zwalniany, a wideo gra dalej w wątku natywnym.
- [ ] **Offline** — aplikacja nie wykonuje żądań sieciowych (można sprawdzić w monitorze zasobów); w stopce „Offline • Zero telemetry”.
- [ ] **Instalator NSIS** — instalacja per-user bez UAC, skrót w menu Start, ikona w trayu (`icons/tray.png`), deinstalacja usuwa pliki programu (dane w `%APPDATA%` zostają).
- [ ] **CI** — push na `main` tworzy release `nightly-<sha>` z instalatorem `.exe` i plikiem `.sha256`; tag `latest-windows` wskazuje najnowszy build.

---

## Znane ograniczenia

- Twardy limit FPS nie jest wymuszany (szczegóły wyżej) — wybór jest zapisywany i raportowany.
- Odtwarzanie opiera się na MFPlay/EVR i działa na Windows 10/11; wsparcie zależy od kodeków obecnych w Media Foundation (H.264/H.265/AV1 w zależności od systemu i sterowników). Pliki z nietypowym kodekiem mogą nie zostać odtworzone — wtedy pokazujemy komunikat, a pierwsza klatka/placeholder pozostaje tapetą statyczną.
- Zmiana rozdzielczości lub układu monitorów w trakcie odtwarzania nie przelicza automatycznie pozycji istniejących okien wideo (chyba że warstwa `WorkerW` zostanie odtworzona) — w takim wypadku ponownie zastosuj tapetę (Set live / Restart), aby osadzić wideo w nowych granicach.
- Brak podpisu kodu instalatora — SmartScreen może pokazać ostrzeżenie.

## Licencje i podziękowania

- Ikony: [OreoUI Doodle Icons](https://doodle.oreoui.com) (MIT) — pakiet `@oreo-design/doodle-icons`; brakujące w darmowym secie glify (pause, battery, volume, volume-x, restore) dorysowane w `src/components/Doodle.tsx`.
- Logo: `images/tapeete.png` — odręczny monitor; wektorowa wersja inline w `src/components/Logo.tsx` i favicon `public/logo.svg`.
- Stack: Tauri v2, React 19, TypeScript, Vite, Tailwind CSS 3.4, Radix UI, shadcn/ui, Sonner, Rust, windows-rs 0.62.
