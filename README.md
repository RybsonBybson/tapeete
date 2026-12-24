# tapeete

Lekki silnik tapet wideo dla Windows zbudowany w **Tauri v2** (Rust + React + TypeScript). Odtwarza Twoje własne pliki `.mp4` za ikonami pulpitu — bez ffmpeg, bez Electrona, bez telemetrii. W zakładce **Discover** możesz też wyszukać darmowe klipy MP4 z 11 źródeł (Mixkit, Coverr, DesktopHut, LiveWallpapers4Free, MoeWalls, WallpaperWaifu, MotionBGs, Vidsplay, Cutestock Footage, ISO Republic i NASA) i jednym kliknięciem pobrać je do biblioteki oraz od razu ustawić jako tapetę na żywo.

> Interfejs aplikacji jest po angielsku (spójny z shadcn/ui i OreoUI Doodle Icons), a dokumentacja i workflow — po polsku.

---

## Najważniejsze cechy

- **Tylko MP4** — import przez wybór pliku lub drag & drop (również wiele plików naraz).
- **Discover (tapety z internetu)** — zakładka z paskiem wyszukiwania, filtrami jakości (All, 720p, 1080p, 2K, 4K, 8K), siatką kart z podglądem (miniatura + wideo odtwarzane po najechaniu, gdy źródło podaje link podglądu) i licznikiem wyników. Źródła: **Mixkit**, **Coverr**, **DesktopHut**, **LiveWallpapers4Free**, **MoeWalls**, **WallpaperWaifu**, **MotionBGs**, **Vidsplay**, **Cutestock Footage**, **ISO Republic** i **NASA** (wszystkie bez kluczy API); „Load more” dociąga kolejne strony źródeł, które obsługują paginację. Karta pokazuje źródło, jakość (720p/1080p/2K/4K/8K/HD), tytuł, opis i link do strony źródłowej. Przycisk **Download** pobiera plik bezpośrednio z serwera źródła, zapisuje go w bibliotece i od razu uruchamia jako tapetę na żywo; w trakcie widać postęp (%, „Setting live…”). W danej chwili trwa tylko jedno pobieranie, a pobrane kafle zmieniają przycisk na „Set live”. Ostatnie zapytanie i filtr jakości są zapamiętywane lokalnie (`localStorage`), więc po restarcie Discover wraca do ostatniego wyszukiwania; podgląd hover jest demontowany po przejściu do Library, a jeśli pobrana tapeta zniknie z biblioteki, kafelek wraca do „Download”. Uczciwie: filtr jakości pokazuje tylko warianty, które dane źródło naprawdę udostępnia (bez rekompresji) — DesktopHut ma wyłącznie podgląd 720p (pełna scena jest w `.zip` dla Wallpaper Engine), ISO Republic jest tylko w „All” z etykietą HD (API nie podaje wymiarów), a warianty 2K/4K/8K LiveWallpapers4Free są w HEVC (H.265), więc wymagają kodeka HEVC w Windows. Hover z wideo mają źródła z linkiem podglądu w listingu (Mixkit, Coverr, DesktopHut, MotionBGs); pozostałe pokazują samą miniaturę.
- **Filtr biblioteki** — gdy biblioteka ma co najmniej 6 tapet, nad siatką pojawia się pole filtrowania po tytule (skrót `/`). Licznik zmienia się na „X of Y wallpapers”, pole ma przycisk czyszczenia (oraz `Esc`), a brak trafień pokazuje czytelny pusty stan z „Clear filter”. Panel „On your desktop now” pozostaje widoczny niezależnie od filtra.
- **Skróty klawiszowe** — `Ctrl+1` / `Ctrl+2` przełącza Library / Discover, `Ctrl+K` otwiera Discover i ustawia kursor w wyszukiwaniu, `/` fokusuje wyszukiwanie Discover lub filtr biblioteki, `Esc` czyści / opuszcza pole, a `Ctrl+,` otwiera Settings. Podpowiedzi są w tooltipach, przy polach (podpowiedź `/`) i w Settings → Shortcuts; skróty nie są aktywne podczas otwartego dialogu ani panelu ustawień.
- **Czytelne błędy odtwarzania** — gdy wideo nie może wystartować (np. brak kodeka HEVC lub błąd Media Foundation), panel „On your desktop now” pokazuje trwały komunikat błędu (nie tylko znikający toast) z przyciskiem „Try again”.
- **Podgląd głośności na żywo** — przesuwanie suwaka Volume przy wyłączonym „Muted” od razu zmienia głośność w działającym odtwarzaczu (komenda `preview_volume`, bez zapisu na dysk); wartość zapisuje się w `config.json` po puszczeniu suwaka.
- **Natychmiastowy podgląd** — pierwsza klatka wideo (`t = 0`) jest wyciągana natywnie przez **Windows Media Foundation** (`IMFSourceReader` → RGB32 → JPEG ~88%) i od razu ustawiana jako statyczna tapeta Windows (`SystemParametersInfoW`), zanim wystartuje wideo.
- **Odporność na złe pierwsze klatki** — jeśli `t = 0` jest czarne, białe lub jednolite (typowe dla fade-inu, dogrywania kodera albo pustego leadera), ekstraktor automatycznie przeskakuje do kolejnych znaczników czasu (do ~9 s, ograniczonych długością klipu) i wybiera pierwszą klatkę z realną treścią. Gdy żadna nie przejdzie progu, zostaje najlepsza znaleziona klatka, a przy całkowitym błędzie dekodowania — płaski placeholder. Bez ręcznego wybórki klatki i bez ffmpeg.
- **Odtwarzanie za ikonami pulpitu** — bezramkowe okno (`WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`) osadzone w warstwie `WorkerW`/`Progman` przez `MFPlay` (`IMFPMediaPlayer`, sprzętowe dekodowanie przez EVR). Ikony, pasek zadań i okna działają normalnie.
- **Zero ffmpeg** — zarówno ekstrakcja pierwszej klatki, jak i odtwarzanie korzystają wyłącznie z natywnego Media Foundation. Brak sidecara w `src-tauri/binaries/`.
- **Auto-update (podpisany)** — `tauri-plugin-updater`: przy starcie (gdy `autoUpdate` jest włączone) aplikacja sprawdza feed `latest.json` na GitHub Releases i pobiera nowszą wersję w tle; instalacja i restart dopiero po kliknięciu „Restart & install”. Każde pobranie jest weryfikowane kluczem publicznym Ed25519 zaszytym w `tauri.conf.json`, więc podmieniony plik nie przejdzie weryfikacji. Postęp pobierania widać w topbarze (pigułka „Update …%”) oraz w Settings → Updates i About.
- **Multi-monitor** — wybór: monitor główny, wszystkie monitory albo konkretny monitor (`monitor:\\.\DISPLAYn`).
- **Auto-pauza** — pełny ekran/gry (`SHQueryUserNotificationState` + geometria okna na pierwszym planie), blokada sesji i wyłączony ekran (`WM_WTSSESSION_CHANGE` + `WM_POWERBROADCAST`), zasilanie z baterii (`GetSystemPowerStatus`). Po powrocie odtwarzanie wznawia się samo.
- **Ikona aplikacji i zasobnika** — `images/icon.png` (odręczny monitor z kolorowymi plamami na białym tle, ten sam co `images/tapeete.png`) trafia do wszystkich ikon aplikacji (`src-tauri/icons/`) oraz `tray.png`; w UI `Logo.tsx` pokazuje dokładnie tę samą grafikę (titlebar, About, ekran ładowania), a favicon to `public/icon.png`. Nie ma już niebieskiego kafelka z białym glifem.
- **Zachowanie w tle** — zamknięcie okna (X) ukrywa je do zasobnika i nie zatrzymuje tapety; odtwarzanie działa dalej w natywnym wątku, a auto-pauza nadal obowiązuje. Lewy klik na ikonę w trayu przywraca okno, menu tray daje Open, Pause/Resume, Next wallpaper, Settings oraz Quit — dopiero Quit kończy wątek odtwarzania i zamyka proces. Tooltip ikony w trayu pokazuje stan: `tapeete · idle`, `tapeete · live`, `tapeete · paused` lub np. `tapeete · paused (fullscreen app)`.
- **Autostart i start ukryty** — przez `tauri-plugin-autostart` (wpis w rejestrze Windows) oraz opcję „Start in tray”.
- **Jeden egzemplarz aplikacji** — `tauri-plugin-single-instance`.
- **Zero bloatu** — biblioteka w UI używa wyłącznie statycznych miniatur `preview.jpg` (`loading="lazy"`, `decoding="async"`), nigdy znacznika `<video>`. Jedyny wyjątek to podgląd na hover w zakładce Discover (jeden `<video>` naraz, tylko dla kafelka pod kursorem, z fallbackiem do miniatury).
- **Wygląd** — odręczny styl spójny z logo `images/tapeete.png` (monitor narysowany grubą kreską), płaskie kolory bez gradientów: baza `#0F1013`, powierzchnie `#17181D`, obramowania `#2A2C34`, kobalt `#4276C4`, zieleń `#289443`, magenta `#B5348E`, rdza `#C45C43`; ikony **OreoUI Doodle Icons** (MIT) + kilka własnych stroke'ów w tym samym stylu (pause, battery, volume, volume-x, restore).
- **Minimalistyczne ustawienia** — cztery zwarte sekcje (Playback, Display, Auto-pause, Startup) plus krótka notka „w tle” oraz sekcje Updates i Shortcuts (ściągawka skrótów klawiszowych): krótkie etykiety, przełączniki i pigułki zamiast rozbudowanych opisów; wszystko zapisuje się natychmiast.
- **Dostępność** — widoczne obramowania fokusa (`focus-visible`), `aria-pressed` na filtrach jakości, `aria-live` na licznikach, ukryte komunikaty dla czytników ekranu przy filtrowaniu biblioteki; przy `prefers-reduced-motion: reduce` animacje i przejścia są wyłączane.

---

## Jak to działa

### Discover — skąd pochodzą tapety

Zakładka **Discover** (przełącznik `Library` / `Discover` w pasku tytułu, obie zakładki zostają zamontowane, więc wyniki i scroll nie giną przy przełączaniu) pobiera publiczne strony wyszukiwania i wyciąga z nich dane klipów:

- **Mixkit** — `https://mixkit.co/free-stock-video/discover/<slug>/?page=N` (24 wyniki na stronę; zapytanie jest slugowane, np. `neon city` → `neon-city`). Miniatura `https://assets.mixkit.co/videos/<id>/<id>-thumb-360-0.jpg`, podgląd `-360.mp4`. Pobieranie: filtr **All** i **720p** → `-720.mp4`, filtr **1080p** → `-1080.mp4` (dostępne, sprawdzone; `-4k.mp4` zwraca 403). Strona 1 i kolejne „Load more” (do 16 stron).
- **Coverr** — `https://coverr.co/s?q=<query>` (strona 1; Coverr nie udostępnia działającej paginacji w HTML). Miniatura `.../thumbnail?width=520`, podgląd `.../360p.mp4`. Pobieranie: filtr **All** i **1080p** → `.../1080p.mp4`, filtr **720p** → `.../720p.mp4` (wyższe warianty zwracają 404). Kafle z `premium` / `watermark` w slugu są pomijane.
- **DesktopHut** — `https://www.desktophut.com/search/<slug>?page=N` (17 wyników na stronę; slug zapytania, strona 1 i kolejne „Load more”). Miniatura `.webp` z `https://www.desktophut.com/images/`, podgląd hover `...-preview.mp4` (480×270, ~2,5 s) z `https://media.desktophut.com/previews/`. Strona klipu to paczka **Wallpaper Engine** (`.zip` ze `scene.pkg`), a publiczny plik MP4 to tylko podgląd `-player.mp4` (1280×720, ~10 s). Dlatego pobieranie najpierw czyta stronę klipu, wyciąga `<source src="…-player.mp4">` i zapisuje właśnie ten podgląd jako tapetę 720p (karta mówi o tym wprost). Filtr **720p** i **All** pokazują DesktopHut; filtry 1080p/2K/4K/8K pomijają to źródło, bo nie oferuje takich plików.
- **LiveWallpapers4Free** — publiczne REST API WordPressa `https://livewallpapers4free.com/wp-json/wp/v2/posts?search=<query>&page=N&per_page=24&orderby=relevance&_embed=wp:featuredmedia&_fields=…` (`per_page=24` dla All, `36` dla filtrów jakości, bo nie każdy post ma dany wariant; 12 lub mniej wyników na stronę po przycięciu). Miniatura z `wp:featuredmedia` (768×432). W treści posta są linki do wariantów: `…-HD-live.mp4` (H.264, 1920×1080), `…-2k-live.mp4` (2560×1440, HEVC), `…-4k-live.mp4` (3840×2160, HEVC) i `…-8k-live.mp4` (HEVC) — wszystkie prowadzą do `https://livewallpapers4free.com/download/<id>/` (serwer zwraca MP4 z `Content-Disposition` i wymaga `Referer` z serwisu, co backend wysyła). Filtr **All** i **1080p** wybierają link HD (H.264); filtr **2K**/**4K**/**8K** wybiera odpowiedni wariant HEVC (opisywany na karcie jako HEVC). Brak podglądu hover, bo wideo w serwisie jest w HEVC, którego WebView2 może nie odtworzyć. Strona poza zakresem zwraca HTTP 400 `rest_post_invalid_page_number` — backend traktuje to jako koniec listy.
- **MoeWalls** — `https://moewalls.com/?s=<query>` (strona 1) i `https://moewalls.com/page/N/?s=<query>` (kolejne strony „Load more”, do 16). Karty `article.entry-tpl-grid` z klasą `resolutions-<W>x<H>` (z niej jakość: 720p/1080p/2K/4K/8K), link `a.g1-frame[title]` i miniatura `-thumb-364x205.jpg`. Pobieranie czyta stronę posta, wyciąga `<a id="moe-download" data-url="…">` i zamienia token na `https://go.moewalls.com/download.php?video=<token>` (MP4 z `Content-Disposition`, wymaga `Referer` serwisu). Brak podglądu hover w wynikach (strona posta ma webm, ale wyszukiwanie go nie pobiera).
- **WallpaperWaifu** — `https://wallpaperwaifu.com/?s=<query>` i `https://wallpaperwaifu.com/page/N/?s=<query>` (do 16 stron). Karty `article.wall-grid-item` z `resolutions-<W>x<H>`, link `a[title]` i miniatura `-thumb-350x233.jpg`. Pobieranie: strona posta → `<a id="wf-download" data-url="…">` → `https://go.wallpaperwaifu.com/download.php?video=<token>` (MP4 z `Content-Disposition`, wymaga `Referer` serwisu). Brak podglądu hover w wynikach.
- **MotionBGs** — `https://motionbgs.com/search?q=<query>&page=N` (do 16 stron). Karty `a[title][href=/slug]`, miniatura `/i/c/364x205/media/<id>/<stem>.jpg`, jakość w `.frm` (`4K` albo `HD`). Pojedyncze tagi powodują przekierowanie 302 na `/tag:<slug>/` bez parametru strony, więc backend przed podążeniem dokleja numer strony (`/tag:<slug>/N/`). Pobieranie bezpośrednio z `https://motionbgs.com/dl/4k/<id>/` lub `https://motionbgs.com/dl/hd/<id>/` (MP4). Filtr **All** bierze 4K, gdy karta go ma, inaczej HD (etykieta 1080p); **1080p** zawsze `/dl/hd/<id>/`; **4K** tylko karty 4K. Podgląd hover: `https://motionbgs.com/media/<id>/<stem>.960x540.mp4` (MP4). Źródło nie oferuje 720p/2K/8K.
- **Vidsplay** — WP REST `https://www.vidsplay.com/wp-json/wp/v2/posts?search=<query>&page=N&per_page=24&_embed=wp:featuredmedia&_fields=…` (do 16 stron; poza zakresem HTTP 400 `rest_post_invalid_page_number` oznacza koniec listy). Miniatura z `wp:featuredmedia`. Pobieranie czyta stronę posta i wyciąga podpisany link Vimeo `https://player.vimeo.com/progressive_redirect/download/…mp4` (`meta[itemprop="contentURL"]`); Vimeo przekierowuje na `vod-progressive-ak.vimeocdn.com` (oba hosty są na liście dozwolonych, backend sprawdza finalny host). Jakość **1080p** (filtr **All** i **1080p**; Vimeo zwraca wariant `(1080p)`). Brak podglądu hover, bo podpisany link Vimeo wygasa i jest pobierany dopiero przy kliknięciu.
- **Cutestock Footage** — `https://cutestockfootage.com/search/<slug>/` i `https://cutestockfootage.com/search/<slug>/page/N/` (po 9 kart na stronę, do 16 stron). Karty `article[itemtype*=VideoObject]` z `a.grid-link[title]`, miniaturą z `wp-content/uploads` i `meta[itemprop="width"]`/`height` (z nich jakość; większość to 1920×1080). Pobieranie: strona posta → `meta[itemprop="contentURL"]` z podpisanym linkiem Vimeo `player.vimeo.com/progressive_redirect/download/…mp4` → przekierowanie na `vod-progressive-ak.vimeocdn.com`. Filtry pokazują tylko karty, których metadane odpowiadają wybranej jakości. Brak podglądu hover (podpisany link Vimeo).
- **ISO Republic** — WP REST niestandardowego typu `https://isorepublic.com/wp-json/wp/v2/video_post?search=<query>&page=N&per_page=24&_embed=wp:featuredmedia&_fields=…` (do 16 stron). Miniatura z `wp:featuredmedia`. Pobieranie: strona posta → `<meta itemprop="contentUrl" content="https://isorepublic.com/wp-content/uploads/…mp4">` lub `<source src="…mp4">`; plik MP4 leży na `isorepublic.com`. API nie podaje wymiarów (strona klipu pokazuje np. 1920×1080), więc karta ma etykietę **HD**, a źródło jest tylko w filtrze **All** (nie udajemy filtrów 1080p/4K bez danych). Brak podglądu hover.
- **NASA** — `https://images-api.nasa.gov/search?media_type=video&q=<query>&page=N&page_size=24`; `nasa_id` bywa ze spacjami (linki są URL-encode). Miniatura `links[0].href` z `images-assets.nasa.gov`. Pobieranie: **All** i **1080p** → `…/video/<id>/<id>~large.mp4` (sprawdzone 1920×1080, H.264), **720p** → `~medium.mp4` (1280×720); `~orig.mp4` bywa 4K, ale bywa też większy niż limit 512 MB, więc nie jest używany. Filtr **All** daje wariant 1080p. Brak podglądu hover; strona klipu to `https://images.nasa.gov/details/<id>`.

**Filtry jakości** (`All`, `720p`, `1080p`, `2K`, `4K`, `8K`) są przekazywane do backendu przy każdym wyszukiwaniu i „Load more”. `All` oznacza domyślny wybór każdego źródła (Mixkit 720p, Coverr 1080p, DesktopHut 720p preview, LiveWallpapers4Free HD H.264, MoeWalls/WallpaperWaifu wg rozdzielczości karty, MotionBGs 4K gdy jest inaczej HD, Vidsplay 1080p, Cutestock wg metadanych, ISO Republic HD, NASA 1080p). Konkretny filtr zawęża listę do wariantów, które źródło naprawdę ma: **720p** → Mixkit, Coverr, DesktopHut, NASA (medium); **1080p** → Mixkit, Coverr, LiveWallpapers4Free HD, MoeWalls, WallpaperWaifu, MotionBGs HD, Vidsplay, Cutestock, NASA (large); **2K** → LiveWallpapers4Free (HEVC), WallpaperWaifu i Cutestock (gdy karta ma 2560×1440); **4K** → LiveWallpapers4Free (HEVC), MoeWalls, WallpaperWaifu, MotionBGs i Cutestock (gdy karta ma 4K); **8K** → tylko LiveWallpapers4Free (HEVC). Backend nie rekompresuje ani nie skaluje wideo w locie.

Wyniki wszystkich źródeł są pobierane równolegle, przeplatane (na przemian) i deduplikowane. Gdy jedno źródło chwilowo zawiedzie, pozostałe nadal zwracają wyniki; błąd pojawia się dopiero, gdy nic nie wróciło i źródła zwróciły błędy. Mixkit bywa wrażliwy na bursty żądań (403/429), dlatego backend ponawia próbę z krótkim backoffem. Karty w interfejsie korzystają z miniatur i podglądów hostowanych przez źródła (żądania idą bezpośrednio z WebView do serwerów źródeł), a przycisk źródła otwiera oryginalną stronę klipu w domyślnej przeglądarce.

Pobieranie w backendzie (`src-tauri/src/discover.rs`) jest ograniczone do HTTPS, hostów `assets.mixkit.co`, `cdn.coverr.co`, `media.desktophut.com`, `livewallpapers4free.com` / `www.livewallpapers4free.com`, `moewalls.com` / `www.moewalls.com` / `go.moewalls.com`, `wallpaperwaifu.com` / `www.wallpaperwaifu.com` / `go.wallpaperwaifu.com`, `motionbgs.com` / `www.motionbgs.com`, `vidsplay.com` / `www.vidsplay.com`, `cutestockfootage.com` / `www.cutestockfootage.com`, `isorepublic.com` / `www.isorepublic.com`, `images-assets.nasa.gov`, `player.vimeo.com` i finalnego `vod-progressive-ak.vimeocdn.com`. Dozwolone są pliki `.mp4` oraz specjalne endpointy zwracające MP4: LiveWallpapers4Free `/download/<cyfry>/`, MotionBGs `/dl/(4k|hd)/<cyfry>/` i `go.moewalls.com`/`go.wallpaperwaifu.com` `/download.php?video=<token>`. Dla DesktopHut, MoeWalls, WallpaperWaifu, Vidsplay, Cutestock, ISO Republic backend najpierw czyta stronę klipu (tokeny i podpisane linki Vimeo są krótkotrwałe, więc pobiera je dopiero przy kliknięciu); linki Vimeo przekierowują na `vod-progressive-ak.vimeocdn.com`. Po przekierowaniach sprawdzany jest finalny host i schemat. Plik trafia do `%APPDATA%\com.tapeete.wallpaper\tmp\dl-<uuid>\video.mp4` (limit 512 MB), jest sprawdzany pod kątem sygnatury MP4 (`ftyp`), a potem importowany jak zwykły plik z tytułem z karty — z pierwszą sensowną klatką, `meta.json` i natychmiastowym ustawieniem tapety. Katalog tymczasowy jest usuwany po imporcie (również przy błędzie) oraz przy starcie aplikacji. Postęp leci do UI zdarzeniem `discover://download`.

**Licencje i atrybucja:** klipy należą do ich autorów i podlegają licencjom/regulaminom Mixkit, Coverr, DesktopHut, LiveWallpapers4Free, MoeWalls, WallpaperWaifu, MotionBGs, Vidsplay, Cutestock Footage, ISO Republic i NASA. DesktopHut w `.zip` udostępnia sceny Wallpaper Engine — aplikacja pobiera wyłącznie publiczny podgląd 720p i nie uruchamia scen `.pkg`. tapeete niczego nie hostuje ani nie redystrybuuje — pobiera plik bezpośrednio z serwera źródła. Przed użyciem komercyjnym sprawdź aktualne warunki licencji na stronie klipu (link na karcie).

### Przepływ importu

1. Wybierasz plik `.mp4` (dialog) lub upuszczasz go na okno.
2. Plik jest kopiowany do biblioteki: `%APPDATA%\com.tapeete.wallpaper\library\<uuid>\video.mp4`.
3. Media Foundation dekoduje pierwszą sensowną klatkę i zapisuje `preview.jpg` (jakość 88) obok wideo; przy niepowodzeniu powstaje płaski placeholder. Zapisywany jest `meta.json` (tytuł, rozdzielczość, czas, źródłowe FPS, rozmiar). **Złe pierwsze klatki:** kandydaci to `t = 0` oraz 350, 700, 1100, 1600, 2200, 3000, 4000, 5500, 7500 i 9000 ms (przycięte do długości klipu minus 250 ms). Klatka jest odrzucana, gdy >90% próbek jest prawie czarna, >94% prawie biała lub wariancja jasności jest zbyt niska (jednolita plama); brana jest pierwsza dobra, a w ostateczności najlepiej oceniona. **Orientacja:** bufor RGB32 bywa top-down lub bottom-up — kod sprawdza znak `MF_MT_DEFAULT_STRIDE` (dodatni = top-down, ujemny = bottom-up) i odwraca wiersze tylko dla bottom-up, więc pierwsza klatka nigdy nie jest do góry nogami.
4. `preview.jpg` **natychmiast** staje się tapetą pulpitu przez `SystemParametersInfoW(SPI_SETDESKWALLPAPER, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE)`.
5. Silnik wideo startuje odtwarzanie w pętli za ikonami (koniec klipu wykrywany przez `GetState() == MFP_MEDIAPLAYER_STATE_STOPPED` → `SetPosition(0)` → `Play()`).

Przy imporcie wielu plików wszystkie trafiają do biblioteki, a ostatni z nich zostaje uruchomiony na żywo.

### Praca w tle — co dokładnie się dzieje

| Akcja | Co robi aplikacja | Czy tapeta gra? |
| --- | --- | --- |
| Zamknięcie okna (X) | Okno zostaje ukryte w zasobniku (`CloseRequested` → `hide()`), proces żyje | Tak, dalej w natywnym wątku |
| Minimalizacja | Zwykłe zwinięcie do paska zadań | Tak |
| Lewy klik na ikonę tray | Przywraca i fokusuje okno | Tak, bez przerwy |
| Tray → Pause / Resume | Pauza/wznowienie odtwarzania | Zależnie od stanu |
| Tray → Next wallpaper | Przełącza na następny plik z biblioteki | Tak |
| Tray → Settings | Otwiera okno i panel ustawień | Tak |
| Tray → Quit | `controller.shutdown()` zatrzymuje wątek MFPlay i kończy proces | Nie — zostaje ostatnia klatka/statyczna tapeta |
| Start in tray | Start ukryty, po ~0,8 s wznawiany jest `lastWallpaper` | Tak, jeśli był zapisany |
| Auto-update | Gdy `autoUpdate` włączone: sprawdzenie i pobieranie w tle przy starcie; instalacja dopiero po „Restart & install” | Tak, aktualizacja nie przerywa tapety do restartu |
| Discover → Download | Pobranie klipu w tle (z postępem), import i podmiana tapety na nową | Do momentu zakończenia importu gra poprzednia; potem od razu nowa |

Zamknięcie okna nie zwalnia procesu WebView2 — okno jest tylko ukryte, więc otwarcie z trayu jest natychmiastowe. Auto-pauza (pełny ekran, blokada, ekran wyłączony, bateria) działa również wtedy, gdy okno jest ukryte.

### Auto-pauza — co jest czym

| Stan | Źródło sygnału | Efekt |
| --- | --- | --- |
| Pełny ekran / gra / prezentacja | `SHQueryUserNotificationState` + `GetForegroundWindow` + `GetWindowRect` | pauza (opcja `pauseOnFullscreen`) |
| Blokada sesji / wylogowanie | `WM_WTSSESSION_CHANGE` (`WTSRegisterSessionNotification`) | pauza (opcja `pauseOnLock`) |
| Ekran wyłączony / wygaszony | `WM_POWERBROADCAST` + `GUID_CONSOLE_DISPLAY_STATE` | pauza (opcja `pauseOnLock`) |
| Uśpienie komputera | `PBT_APMSUSPEND` / `PBT_APMRESUMEAUTOMATIC` | pauza (opcja `pauseOnLock`) |
| Zasilanie z baterii | `GetSystemPowerStatus` + `GUID_ACDC_POWER_SOURCE` | pauza (opcja `pauseOnBattery`, domyślnie wyłączona) |
| Pauza ręczna | przycisk Pause / tray | `userPaused`, wznawiana ręcznie |

### Skróty klawiszowe

| Skrót | Działanie |
| --- | --- |
| `Ctrl+1` / `Ctrl+2` | przełączenie Library / Discover |
| `Ctrl+K` | otwiera Discover i ustawia kursor w polu wyszukiwania (zaznacza dotychczasowe zapytanie) |
| `/` | w Discover fokusuje wyszukiwanie; w Library (gdy widoczne jest pole filtra) fokusuje filtr biblioteki |
| `Esc` | w polu wyszukiwania / filtra czyści tekst, a gdy jest pusty, zdejmuje fokus |
| `Ctrl+,` | otwiera Settings |

Skróty nie przechwytują zwykłego pisania (poza `Ctrl+1/2`, `Ctrl+K`, `Ctrl+,`) i są nieaktywne, gdy otwarty jest dialog lub panel ustawień. Pola wyszukiwania pokazują podpowiedź `/` po prawej stronie, dopóki nie mają fokusu.

### Pliki danych

```
%APPDATA%\com.tapeete.wallpaper\
├─ config.json
├─ library\
│  └─ <uuid>\
│     ├─ video.mp4
│     ├─ preview.jpg
│     └─ meta.json
└─ tmp\                         # tylko w czasie pobierania z Discover, czyszczone po imporcie i przy starcie
```

Ostatnie wyszukiwanie Discover (`query` + `quality`) jest zapisywane wyłącznie lokalnie w `localStorage` WebView2 pod kluczem `tapeete.discover.lastSearch` — nie jest częścią `config.json` ani nie jest nigdzie wysyłane. Pusty wpis (popularne picks + filtr All) usuwa klucz.

Domyślna konfiguracja (`config.json`): `fps: 60`, `muted: true`, `volume: 60`, `monitor: "primary"`, `pauseOnFullscreen: true`, `pauseOnLock: true`, `pauseOnBattery: false`, `autostart: false`, `startMinimized: false`, `autoUpdate: true`, `lastWallpaper: null`.

### Auto-update — jak to działa

- **Kanał:** `https://github.com/RybsonBybson/tapeete/releases/download/latest-windows/latest.json` (ruchomy tag `latest-windows`, nadpisywany po każdym commicie na `main`). Repozytorium musi być **publiczne** — aplikacja pobiera feed i instalator anonimowo z GitHub Releases (dla prywatnego repo GitHub zwraca 404).
- **Start:** gdy `autoUpdate` jest włączone, aplikacja po wczytaniu biblioteki sprawdza feed i — jeśli jest nowsza wersja — od razu ją pobiera w tle (bez instalacji).
- **Instalacja:** dopiero po kliknięciu „Restart & install” (Settings → Updates / About). `downloadAndInstall`/`install` weryfikuje podpis, uruchamia instalator NSIS w trybie `passive` i restartuje aplikację (`tauri-plugin-process`).
- **Wersjonowanie:** CI ustawia patch równy `github.run_number` (`0.1.<run_number>`), więc każdy nightly jest ściśle nowszy w SemVer i updater widzi kolejne buildy.
- **Klucze:** publiczny klucz Ed25519 jest w `src-tauri/tauri.conf.json` → `plugins.updater.pubkey`. Prywatny klucz **nigdy nie trafia do repo** — trzymaj go lokalnie (np. `%USERPROFILE%\.tauri\tapeete.key`) i w sekretach GitHub.

Jednorazowa konfiguracja sekretu (po wygenerowaniu klucza `npx tauri signer generate -w %USERPROFILE%\.tauri\tapeete.key`):

```powershell
gh secret set TAURI_SIGNING_PRIVATE_KEY --body (Get-Content "$env:USERPROFILE\.tauri\tapeete.key" -Raw)
# jeśli klucz ma hasło:
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD
```

Bez sekretu `TAURI_SIGNING_PRIVATE_KEY` workflow celowo zatrzyma się z czytelnym komunikatem (podpisany build jest wymagany przez updater).

### ⚠️ Szczera uwaga o limicie FPS

Wybór **24 / 30 / 60 FPS** w ustawieniach jest w pełni działającym ustawieniem konfiguracji: jest zapisywany w `config.json`, wysyłany do silnika wideo (`update_options`), uwzględniany w statusie (`WallpaperStatus.fps`) i widoczny w UI. **Nie jest jednak twardym limitem klatek** — użyty do odtwarzania `IMFPMediaPlayer` (MFPlay + EVR) nie udostępnia API do ograniczania liczby prezentowanych klatek, więc wideo odtwarza się z natywnym rytmem źródła (frame pacing). Twarde 24/30/60 FPS wymagałoby własnego prezentera EVR/D3D11 z kontrolą czasu prezentacji (np. kolejkowanie próbek i `IMFVideoSampleAllocator`/`IMFPresentationClock`). Nie udajemy, że tego robimy. Działające naprawdę są: wyciszenie, głośność, pauza automatyczna, wybór monitorów, autostart.

---

## Struktura projektu

```
tapeete/
├─ .github/
│  └─ workflows/
│     └─ windows-release.yml        # CI: build NSIS + GitHub Release (nightly-<sha> + latest-windows)
├─ images/                          # tapeete.png + icon.png i ikony PNG, weryfikowane w CI
├─ public/
│  └─ icon.png                      # favicon (ta sama grafika co ikona aplikacji)
├─ src/
│  ├─ App.tsx                       # stan, import, drag&drop, zdarzenia, skróty klawiszowe, auto-update, dialogi
│  ├─ main.tsx                      # root + UpdateProvider
│  ├─ index.css                     # tokeny, płaskie tło, scrollbar
│  ├─ assets/
│  │  └─ app-icon.png               # kopia images/icon.png dla Logo.tsx
│  ├─ lib/
│  │  ├─ api.ts                     # wrappery invoke/listen/convertFileSrc
│  │  ├─ updater.ts                 # hook useUpdater: check / download / install / relaunch
│  │  ├─ types.ts                   # typy TS 1:1 z modelami Rust (camelCase)
│  │  └─ utils.ts                   # formatowanie, etykiety statusów, cn()
│  └─ components/
│     ├─ Doodle.tsx                 # Icon: OreoUI DoodleIcon + własne stroke'i
│     ├─ Logo.tsx                   # prawdziwa ikona aplikacji (src/assets/app-icon.png)
│     ├─ UpdateProvider.tsx         # kontekst auto-update dla topbaru, Settings i About
│     ├─ Titlebar.tsx               # pasek tytułu + nawigacja Library/Discover (tooltipy skrótów) + status pills + update + okno
│     ├─ Hero.tsx                   # empty-state z CTA „Import MP4” i „Discover wallpapers”
│     ├─ FeatureCards.tsx           # 3 karty cech
│     ├─ LibraryGrid.tsx            # nagłówek biblioteki, filtr tytułów (6+ tapet), licznik, panel „On your desktop now” z błędem i „Try again”
│     ├─ WallpaperCard.tsx          # kafel z preview.jpg (bez <video>)
│     ├─ DiscoverView.tsx           # wyszukiwanie z zapamiętanym zapytaniem/filtrem, filtry jakości, siatka wyników, podgląd hover, pobieranie + %, skróty
│     ├─ SettingsSheet.tsx          # panel ustawień (Radix Sheet) + sekcje Updates i Shortcuts
│     ├─ AboutDialog.tsx            # okno About + status/check update
│     ├─ DeleteDialog.tsx           # potwierdzenie usunięcia
│     ├─ Footer.tsx                 # wersja + „No accounts • Zero telemetry”
│     ├─ DropOverlay.tsx            # nakładka drag & drop
│     └─ ui/                        # shadcn/ui (ręcznie dopasowane):
│        button, card, badge, dialog, sheet, slider, switch,
│        scroll-area, separator, sonner
├─ src-tauri/
│  ├─ Cargo.toml                    # zależności Rust (windows 0.62, tauri 2, MF, updater, process, reqwest, rustls, regex)
│  ├─ build.rs
│  ├─ tauri.conf.json               # okno, assetProtocol, NSIS, createUpdaterArtifacts, updater
│  ├─ capabilities/default.json     # uprawnienia okna/dialogu/updatera/process
│  ├─ icons/                        # ikony aplikacji + tray.png z tego samego logo (images/icon.png)
│  └─ src/
│     ├─ main.rs / lib.rs           # setup, pluginy (updater, process), tray, watcher, close→hide
│     ├─ config.rs                  # AppConfig (load/save/sanitize)
│     ├─ models.rs                  # WallpaperItem, WallpaperStatus, EnvState, flagi AUTO_*
│     ├─ state.rs                   # AppState + apply_auto_pauses()
│     ├─ media.rs                   # OnceLock MFStartup, COM, wide strings
│     ├─ monitors.rs                # EnumDisplayMonitors → MonitorInfo, targety
│     ├─ thumbnail.rs               # SourceReader → RGB32 → preview.jpg (auto-skip czarnych/jednolitych klatek) + placeholder
│     ├─ library.rs                 # meta.json CRUD, cleanup_stale
│     ├─ desktop.rs                 # SPI_SETDESKWALLPAPER
│     ├─ wallpaper.rs               # wątek MFPlay, WorkerW, pętla, pauzy, status events
│     ├─ watcher.rs                 # WTS, power broadcast, timer 1200 ms (fullscreen/battery)
│     ├─ tray.rs                    # ikona w zasobniku + menu + tooltip ze stanem odtwarzania
│     ├─ actions.rs                 # apply_id / import_file / import_file_named / apply_next
│     ├─ discover.rs                # Discover: parsery 11 źródeł (Mixkit, Coverr, DesktopHut, LiveWallpapers4Free, MoeWalls, WallpaperWaifu, MotionBGs, Vidsplay, Cutestock, ISO Republic, NASA), wyszukiwanie i rozwiązywanie linków, pobieranie z walidacją, otwieranie źródła
│     └─ commands.rs                # komendy Tauri (get_library, import_mp4, preview_volume, search_wallpapers, ...)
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

`get_library`, `import_mp4(path, apply)`, `remove_wallpaper(id)`, `apply_wallpaper(id)`, `stop_wallpaper`, `pause_wallpaper`, `resume_wallpaper`, `toggle_wallpaper`, `apply_next`, `get_config`, `update_config(config)`, `preview_volume(volume)`, `get_status`, `get_app_info`, `list_monitors`, `open_library_folder`, `search_wallpapers(query, page, quality)`, `download_wallpaper(id, url, title)`, `open_source_url(url)`.

Zdarzenia backend → frontend: `wallpaper://status` (pełny `WallpaperStatus`), `ui://open-settings` (kliknięcie „Settings” w trayu) oraz `discover://download` (`{ id, phase: "downloading" | "importing", received, total }`).

### Sieć

Aplikacja nie ma kont, analityki ani telemetrii. Ruch sieciowy wykonuje wyłącznie wtedy, gdy sam go wywołasz:

- **Discover** — pobranie stron/API wyszukiwania (Mixkit, Coverr, DesktopHut, LiveWallpapers4Free, MoeWalls, WallpaperWaifu, MotionBGs, Vidsplay, Cutestock Footage, ISO Republic, NASA), miniaturek i podglądów w WebView, otwarcie strony źródłowej w przeglądarce (nie w aplikacji); dopiero kliknięcie **Download** pobiera plik MP4 z serwera źródła (z nagłówkami `Referer`/`User-Agent` przeglądarki, tak jak zwykła przeglądarka; dla DesktopHut, MoeWalls, WallpaperWaifu, Vidsplay, Cutestock i ISO Republic dodatkowo odczyt strony klipu w celu znalezienia linku do MP4/tokenu).
- **Auto-update** (gdy `autoUpdate` jest włączone) — sprawdzenie `latest.json` i pobranie instalatora z GitHub Releases; można wyłączyć w Settings.

Poza tym aplikacja działa w pełni offline. Stopka mówi „No accounts • Zero telemetry”, a nie „Offline”. Ostatnie wyszukiwanie Discover i filtr jakości trafiają tylko do lokalnego `localStorage` WebView2 i nigdy nie są wysyłane.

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
src-tauri\target\release\bundle\nsis\tapeete_0.1.0_x64-setup.exe
```

Plik wykonywalny bez instalatora: `src-tauri\target\release\tapeete.exe`.

### CI / GitHub Actions

Workflow `.github/workflows/windows-release.yml` uruchamia się przy `push` na `main` oraz ręcznie (`workflow_dispatch`). Na `windows-latest`:

1. instaluje pnpm 9, Node 22 (cache pnpm), Rust stable-msvc (cache Cargo przez `Swatinem/rust-cache`),
2. weryfikuje komplet plików w `images/` (tapeete.png, icon.png i rozmiary ikon) i istnienie modułów natywnego Media Foundation (bez sidecara ffmpeg),
3. sprawdza obecność sekretu `TAURI_SIGNING_PRIVATE_KEY` (bez niego przerywa z instrukcją),
4. `pnpm install --frozen-lockfile`, `pnpm build`,
5. ustawia wersję nightly `0.1.<github.run_number>` w `tauri.conf.json`, `Cargo.toml` i `package.json`, żeby każdy build był nowszy w SemVer,
6. `pnpm tauri build --bundles nsis` z podpisem — powstaje instalator `*_x64-setup.exe`, jego `.sig` (updater) i suma SHA-256,
7. generuje `latest.json` (wersja, `pub_date`, `platforms.windows-x86_64.signature` = treść `.sig`, `url` = asset release'u); nazwa assetu jest wcześniej normalizowana (spacje → kropki), bo GitHub i tak zamienia spacje w nazwach plików release'u, więc `url` musi wskazywać dokładnie na opublikowaną nazwę,
8. publikuje **GitHub Release** z unikalnym tagiem `nightly-<sha>` (prerelease): instalator `.exe`, `.exe.sig`, `.sha256`, `latest.json`,
9. dla `main` usuwa poprzedni release i tag **`latest-windows`** przez API GitHuba, a potem publikuje go od nowa (na bieżącym commicie): instalator `.exe`, `.sig`, `.sha256` i `latest.json` — to jest feed auto-updatera.

Wymagane uprawnienie `contents: write` jest ustawione w workflow; używany jest `GITHUB_TOKEN`.

---

## Checklista testów na Windows

Krótka lista rzeczy do sprawdzenia po `npm run tauri dev` / na zainstalowanym `.exe`:

- [ ] **Import przez przycisk** — „Import MP4” otwiera dialog z filtrem `.mp4`; po wyborze plik pojawia się w bibliotece z miniaturą pierwszej klatki.
- [ ] **Natychmiastowa tapeta** — w momencie importu tapeta pulpitu zmienia się na `preview.jpg`, a chwilę później zaczyna się odtwarzanie wideo.
- [ ] **Orientacja pierwszej klatki** — miniatura `preview.jpg` (a więc i tapeta statyczna) jest prawidłowo obrócona dla klipów z metadanymi top-down i bottom-up (sprawdź np. plik nagrany telefonem); nic nie jest do góry nogami ani lustrzane.
- [ ] **Zła pierwsza klatka** — klip zaczynający się od czerni/bieli/jednolitego koloru (np. fade-in) dostaje miniaturę z pierwszej sensownej klatki (do ~9 s), a nie czarny kwadrat; jeśli cały klip jest jednolity, pokazuje najlepszą klatkę/placeholder.
- [ ] **Ikony i okna** — ikony pulpitu są klikalne, okna rysują się nad wideo, kliknięcia w pulpit nie trafiają do okna wideo; brak migotania przy odświeżaniu pulpitu.
- [ ] **Drag & drop** — upuszczenie jednego `.mp4` (start od razu), kilku `.mp4` (ostatni startuje, reszta w bibliotece) oraz pliku `.txt`/`.mkv` (czytelny komunikat, plik pomijany); nakładka „Drop MP4 to go live” znika po opuszczeniu okna.
- [ ] **Multi-monitor** — w Settings → Display: „Primary display”, „All displays” i konkretny monitor; zmiana celu przebudowuje wideo na wskazanych ekranach.
- [ ] **Pętla** — po zakończeniu klipu wideo startuje ponownie od początku (bez zatrzymania na czarnym tle).
- [ ] **Pauza ręczna** — Pause/Resume w panelu „On your desktop now” i w trayu; status w topbarze: `Live` / `Paused by you`.
- [ ] **Auto-pauza** — uruchom grę/wideo pełnoekranowe → status `Paused · Fullscreen app`; wyjdź → `Live`. Zablokuj sesję (`Win+L`) → pauza; odblokuj → powrót. Wyłącz/wygasz ekran → pauza. Włącz „Pause on battery”, odłącz zasilanie → `Paused · On battery`.
- [ ] **Mute / Volume** — domyślnie wyciszone; po wyłączeniu „Muted” suwak głośności zmienia głośność na żywo już w trakcie przesuwania (`preview_volume`), a wartość zapisuje się w `config.json` po puszczeniu suwaka. W trayu tooltip pokazuje stan (`tapeete · live`, `tapeete · paused (…)`, `tapeete · idle`).
- [ ] **Skróty klawiszowe** — `Ctrl+1`/`Ctrl+2` przełącza Library/Discover, `Ctrl+K` (także z Library i z pola filtra) otwiera Discover i zaznacza tekst w wyszukiwaniu, `/` fokusuje wyszukiwanie Discover albo filtr biblioteki (gdy jest widoczny), `Esc` czyści tekst w polu (puste pole traci fokus), `Ctrl+,` otwiera Settings. Skróty nie działają, gdy otwarty jest Settings/About/Delete; w Settings → Shortcuts widać ściągawkę.
- [ ] **Filtr biblioteki** — przy 6+ tapetach pojawia się pole „Filter your library by title…”. Wpisywanie zawęża kafle po tytule, licznik pokazuje „X of Y wallpapers”, `Esc` lub „×” czyści filtr, brak trafień daje komunikat z „Clear filter”, a panel „On your desktop now” pozostaje widoczny. Po usunięciu tapet poniżej progu filtra pole znika i filtr się resetuje.
- [ ] **Błąd odtwarzania** — przy nieobsługiwanym kodeku lub błędzie startu w panelu „On your desktop now” zostaje trwały czerwony komunikat z treścią błędu i przyciskiem „Try again” (ponawia ustawienie aktywnej tapety); po udanym restarcie komunikat znika.
- [ ] **FPS** — wybór 24/30/60 zapisuje się w `config.json` i jest widoczny w statusie/UI (pamiętaj o zastrzeżeniu o braku twardego limitu klatek opisanym wyżej).
- [ ] **Tray / praca w tle** — zamknięcie okna chowa je do zasobnika (okno zostaje ukryte, aplikacja dalej gra i reaguje na auto-pauzę); menu: Open, Pause/Resume, Next wallpaper, Settings (otwiera okno + panel ustawień), Quit (kończy wątek odtwarzania i proces — tapeta przestaje grać). Lewy klik na ikonę przywraca okno. Ikona w trayu i w pasku zadań to odręczny monitor z logo, a nie niebieski kafelek.
- [ ] **Autostart** — włączenie „Launch at sign-in” dodaje wpis w rejestrze (`HKCU\...\Run`), wyłączenie go usuwa; „Start minimized to tray” powoduje start bez pokazywania okna.
- [ ] **Wznowienie ostatniej tapety** — po restarcie aplikacja wznawia `lastWallpaper` (status `Live`).
- [ ] **Usuwanie** — kosz na kaflu: dialog potwierdzenia → katalog `<uuid>` znika z `%APPDATA%\com.tapeete.wallpaper\library`, a jeśli usunięto aktywną tapetę, startuje następna z biblioteki; po usunięciu ostatniej wraca empty-state Hero.
- [ ] **Zasoby** — w Menedżerze zadań: brak procesu ffmpeg, niskie użycie CPU przy odtwarzaniu 1080p (zależne od dekodera sprzętowego), pamięć aplikacji w rozsądnych granicach (WebView2 utrzymuje współdzielony proces runtime). Po zamknięciu okna do trayu okno jest ukryte (nie zamknięte), a wideo gra dalej w wątku natywnym.
- [ ] **Discover — wyniki i podgląd** — zakładka Discover w pasku tytułu ładuje od razu popularne klipy („abstract”), wpisanie np. `neon city` i Enter pokazuje mieszane wyniki wielu źródeł (Mixkit, Coverr, DesktopHut, LiveWallpapers4Free, MoeWalls, WallpaperWaifu, MotionBGs, Vidsplay, Cutestock Footage, ISO Republic, NASA — w zależności od zapytania i filtra); najechanie na kafelek odtwarza podgląd wideo (Mixkit/Coverr/DesktopHut/MotionBGs), a gdy podglądu nie ma (LiveWallpapers4Free, MoeWalls, WallpaperWaifu, Vidsplay, Cutestock, ISO Republic, NASA) lub się nie wczyta, zostaje miniatura. Po przejściu do Library podgląd hover jest demontowany (żadne `<video>` nie gra w tle). „Load more” dokłada kolejne strony źródeł z paginacją (na końcu „That's everything for this search.”). Sprawdź filtry jakości: **All** (domyślne warianty źródeł), **720p** (Mixkit + Coverr + DesktopHut + NASA medium), **1080p** (Mixkit + Coverr + LiveWallpapers4Free HD + MoeWalls + WallpaperWaifu + MotionBGs HD + Vidsplay + Cutestock + NASA large), **2K** (LiveWallpapers4Free HEVC + WallpaperWaifu + Cutestock), **4K** (LiveWallpapers4Free HEVC + MoeWalls + WallpaperWaifu + MotionBGs + Cutestock), **8K** (tylko LiveWallpapers4Free HEVC) — przełączenie filtra od razu powtarza wyszukiwanie od strony 1, a „Load more” i licznik w nagłówku uwzględniają aktywny filtr. Kliknięcie aktywnego filtra nie powtarza zbędnie żądania.
- [ ] **Discover — zapamiętane wyszukiwanie** — po wyszukaniu np. `rain` z filtrem `1080p` i restarcie aplikacji Discover wraca do tych wyników (pole i aktywny filtr są odtworzone); „Show popular picks” albo wyszukanie z pustym zapytaniem i filtrem All wraca do domyślnych popularnych picks i usuwa wpis `tapeete.discover.lastSearch` z `localStorage`. Jeśli tapeta pobrana z Discover zostanie usunięta z biblioteki, kafelek wraca z „Set live” do „Download”.
- [ ] **Discover — pobieranie i live** — kliknięcie **Download** pokazuje postęp %, potem „Setting live…”, tapeta od razu się zmienia i gra; biblioteka (po przełączeniu na Library) zawiera nowy klip z tytułem z karty, miniaturą i `meta.json`. Sprawdź po jednym klipie z każdego źródła: Mixkit (720p w All/720p oraz 1080p w filtrze 1080p), Coverr (1080p w All/1080p, 720p w filtrze 720p), DesktopHut (strona klipu rozwiązywana do `-player.mp4`, 720p), LiveWallpapers4Free (1080p z `/download/<id>/` wymaga `Referer`; 4K HEVC tylko z filtrem 4K i kodekiem HEVC w Windows), MoeWalls (token z `#moe-download` → `go.moewalls.com`), WallpaperWaifu (token z `#wf-download` → `go.wallpaperwaifu.com`), MotionBGs (`/dl/4k|hd/<id>/`), Vidsplay i Cutestock (podpisany link Vimeo → `vod-progressive-ak.vimeocdn.com`), ISO Republic (`meta itemprop=contentUrl` → MP4 na `isorepublic.com`) oraz NASA (`~large.mp4` 1080p w All/1080p, `~medium.mp4` 720p w filtrze 720p). W trakcie pobrania przyciski pozostałych kart są zablokowane; kafelek pobrany zmienia przycisk na „Set live” i pozwala ponownie go ustawić.
- [ ] **Discover — źródło i błędy** — ikona „external link” otwiera stronę klipu w przeglądarce (tylko domeny obsługiwanych źródeł); przy braku sieci pojawia się czytelny błąd z „Try again”, a puste wyniki mają „Show popular picks” i podpowiedź zależną od filtra. Sprawdź, że nieudane/niepoprawne pliki nie trafiają do biblioteki, a katalog `%APPDATA%\com.tapeete.wallpaper\tmp` jest pusty po zakończeniu.
- [ ] **Testy parserów i build** — `cargo test --manifest-path src-tauri\Cargo.toml` (testy `discover::tests::*`), `cargo check`, `npm run build` przechodzą.
- [ ] **Offline** — bez korzystania z Discover i przy wyłączonym auto-update aplikacja nie wykonuje żadnych żądań sieciowych (można zweryfikować w monitorze zasobów); w stopce „No accounts • Zero telemetry”.
- [ ] **Auto-update (check + download)** — z zainstalowaną starszą wersją uruchom aplikację: w tle pojawia się pigułka „Update …%” w topbarze, postęp rośnie, a w Settings → Updates status zmienia się na „downloaded. Restart to apply it.”; „Restart & install” uruchamia instalator i restartuje aplikację na nową wersję.
- [ ] **Auto-update (błąd/offline)** — przy braku sieci Settings → Updates pokazuje czytelny błąd (bez crasha), a „Check for updates” można powtórzyć; wyłączenie „Auto-download updates” blokuje automatyczne pobieranie przy starcie.
- [ ] **Instalator NSIS** — instalacja per-user bez UAC, skrót w menu Start, ikona w trayu (`icons/tray.png` z logo), deinstalacja usuwa pliki programu (dane w `%APPDATA%` zostają).
- [ ] **CI** — push na `main` publikuje release `nightly-<sha>` (instalator `.exe`, `.exe.sig`, `.sha256`, `latest.json`) oraz ruchomy release `latest-windows` z instalatorem i feedem `latest.json`; wersja to `0.1.<run_number>`, więc kolejny build jest nowszy. Bez sekretu `TAURI_SIGNING_PRIVATE_KEY` workflow zatrzymuje się z instrukcją.

---

## Znane ograniczenia

- Twardy limit FPS nie jest wymuszany (szczegóły wyżej) — wybór jest zapisywany i raportowany.
- Odtwarzanie opiera się na MFPlay/EVR i działa na Windows 10/11; wsparcie zależy od kodeków obecnych w Media Foundation (H.264/H.265/AV1 w zależności od systemu i sterowników). Pliki z nietypowym kodekiem mogą nie zostać odtworzone — wtedy pokazujemy komunikat, a pierwsza klatka/placeholder pozostaje tapetą statyczną.
- Zmiana rozdzielczości lub układu monitorów w trakcie odtwarzania nie przelicza automatycznie pozycji istniejących okien wideo (chyba że warstwa `WorkerW` zostanie odtworzona) — w takim wypadku ponownie zastosuj tapetę (Set live / Restart), aby osadzić wideo w nowych granicach.
- Brak podpisu kodu instalatora — SmartScreen może pokazać ostrzeżenie. (To niezależne od podpisu updatera Ed25519, który weryfikuje pobierane aktualizacje.)
- Auto-update wymaga publicznego repozytorium, ustawionego sekretu `TAURI_SIGNING_PRIVATE_KEY` w repo oraz opublikowanego release'u `latest-windows`. Jeśli zgubisz prywatny klucz, istniejące instalacje nie przyjmą nowych aktualizacji (trzeba będzie je przeinstalować ręcznie nowym instalatorem).
- Discover zależy od publicznego HTML/API 11 źródeł (Mixkit, Coverr, DesktopHut, LiveWallpapers4Free, MoeWalls, WallpaperWaifu, MotionBGs, Vidsplay, Cutestock Footage, ISO Republic, NASA) — jeśli źródła zmienią strukturę stron, zablokują ruch albo ograniczą liczbę żądań (403/429), wyszukiwanie może zwrócić mniej wyników lub błąd do ponowienia; awaria jednego źródła nie blokuje pozostałych. Coverr jest pobierany tylko ze strony 1 wyszukiwania, a Vidsplay i ISO Republic kończą listę po wyczerpaniu stron API. Filtry jakości nie rekompresują wideo — pokazują tylko to, co źródło naprawdę udostępnia: Mixkit 720p/1080p, Coverr 720p/1080p, DesktopHut tylko podgląd 720p (pełna scena jest w `.zip` dla Wallpaper Engine, którego aplikacja nie uruchamia), LiveWallpapers4Free 1080p (H.264) lub 2K/4K/8K (HEVC, wymaga kodeka HEVC w Windows i działającego dekodowania Media Foundation), MoeWalls/WallpaperWaifu/MotionBGs/Cutestock wg rozdzielczości podanej przez źródło, Vidsplay 1080p, ISO Republic tylko All/HD (brak wymiarów w API), NASA 720p/1080p (`~orig.mp4` bywa >512 MB i nie jest używany). Aplikacja nie filtruje treści pod kątem licencji ani AI — sprawdź warunki źródła przed użyciem komercyjnym.

## Licencje i podziękowania

- Ikony: [OreoUI Doodle Icons](https://doodle.oreoui.com) (MIT) — pakiet `@oreo-design/doodle-icons`; brakujące w darmowym secie glify (pause, battery, volume, volume-x, restore) dorysowane w `src/components/Doodle.tsx`.
- Logo: `images/tapeete.png` / `images/icon.png` — odręczny monitor z kolorowymi plamami; ta sama grafika jest w `src/assets/app-icon.png` (UI), `public/icon.png` (favicon), `src-tauri/icons/` (ikony aplikacji) i `src-tauri/icons/tray.png` (zasobnik).
- Stack: Tauri v2, React 19, TypeScript, Vite, Tailwind CSS 3.4, Radix UI, shadcn/ui, Sonner, Rust, windows-rs 0.62, reqwest + rustls (HTTPS w Discover/updaterze), regex.
- Tapety z internetu (Discover): klipy pochodzą z [Mixkit](https://mixkit.co/license/), [Coverr](https://coverr.co/license), [DesktopHut](https://www.desktophut.com/), [LiveWallpapers4Free](https://livewallpapers4free.com/), [MoeWalls](https://moewalls.com/), [WallpaperWaifu](https://wallpaperwaifu.com/), [MotionBGs](https://motionbgs.com/), [Vidsplay](https://www.vidsplay.com/), [Cutestock Footage](https://cutestockfootage.com/), [ISO Republic](https://isorepublic.com/) i [NASA](https://images.nasa.gov/) i podlegają ich licencjom/regulaminom oraz prawom autorów. DesktopHut udostępnia publicznie jedynie podgląd 720p (`-player.mp4`) — pełne sceny `.zip` należą do Wallpaper Engine i nie są przez tapeete pobierane ani uruchamiane. tapeete wyświetla tylko publiczne wyniki i pobiera pliki bezpośrednio z serwerów źródeł; nie jest z nimi powiązany ani przez nie wspierany. Przed publikacją lub użyciem komercyjnym zapoznaj się z licencją konkretnego klipu na jego stronie źródłowej.
