# Takt

Takt pozwala klikać z klawiatury w aplikacjach na Hyprlandzie. W domyślnym trybie Auto pyta każde okno o położenie przycisków, linków i pól przez interfejs dostępności Linuksa (AT-SPI). Tam, gdzie aplikacja nie udostępnia tych danych, może dodatkowo przeanalizować obraz. Obie metody działają lokalnie i dają jeden zestaw etykiet na pulpicie.

**Wywołaj `takt run` wybranym skrótem.** W konfiguracji autora Backspace i I na Ferrisie wysyłają Insert. Wpisz litery widoczne na wybranym elemencie. Ostatnia litera wykonuje kliknięcie. W Rofi tę samą funkcję uruchamia „Klikanie z klawiatury — Takt”.

[Porównanie z Neru, Hints i wl-kbptr na 10 stronach i w 10 aplikacjach](benchmark-pl.md) · [Kod detektora dostępności](../src/ax.rs) · [Analiza obrazu](../src/vision.rs) · [Integracja pulpitu](../integration/)

## Instalacja
Pobierz [archiwum x86-64 i SHA256SUMS](https://github.com/PanBartosz/takt/releases/latest). Sprawdź [zależności](install.md#requirements), następnie uruchom w sesji Hyprlanda.

```sh
sha256sum -c SHA256SUMS &&
tar -xzf takt-v0.2.0-linux-x86_64.tar.gz &&
cd takt-v0.2.0-linux-x86_64 &&
python3 install.py --apply --start &&
~/.local/bin/takt doctor &&
~/.local/bin/takt preview
```

[Przypisz skrót](install.md#bind-a-key) do `~/.local/bin/takt run`. Ustawienia zmienisz przez `takt set layout=mixed size=14`. Polecenie `takt set --session scope=all` uruchamia próbę, którą zakończysz przez `takt reset`. Interfejs wybiera język na podstawie ustawień systemu. Możesz wymusić polski za pomocą `TAKT_LANG=pl`.

Opis Rofi, Ferrisa i panelu poniżej dotyczy konfiguracji autora. Standardowa instalacja otwiera plik JSON w domyślnym edytorze. [Adapter Herdra](../integration/herdr/README.md) wymaga własnych modów.

## Obsługa

| Klawisze w nakładce | Efekt |
|---|---|
| Esc lub Insert | Zamknięcie |
| Backspace | Cofnięcie litery lub poziomu siatki |
| Enter | Nowy odczyt pozycji. W siatce kliknięcie środka zaznaczenia |
| Tab | Przejście na kolejny monitor |
| Spacja | Menu akcji. Kolejna Spacja przywraca lewy przycisk |
| Kropka | W układzie Róg · Vimium odsłania następną etykietę w każdej grupie zachodzących na siebie etykiet |
| Spacja → R, M, D | Prawy przycisk, środkowy przycisk, dwuklik |
| Spacja → H, C | Najazd kursorem, seria kliknięć z ponownym skanowaniem |
| Spacja → F, B, A | Pokaż pola do pisania, przyciski lub odsyłacze. Filtry korzystają wyłącznie z rozpoznanych ról |
| Spacja → W | Najpierw wpisz kod okna, potem kod elementu. Pierwszy wybór nie klika |
| Spacja → Y | Skopiuj adres odsyłacza lub dostępną nazwę kontrolki. Obraz, chronione pola i tekst terminala nie udostępniają tej akcji |
| Spacja → K | Wybierz cel, wpisz od jednej do czterech liter, zatwierdź Enterem. Wyczyszczenie kodu przez Backspace i Enter usuwa przypięcie |
| Spacja → L | Ctrl + klik. W terminalach Herdr pokazuje też słowa, pod którymi może kryć się adres |
| Spacja → V | Przeciąganie. Wybierz początek i koniec, pomiędzy nimi możesz użyć Tab |
| Spacja → S | Przewijanie. H/L w poziomie, J/K w pionie, U/D większy krok. Przytrzymanie powtarza ruch |
| Spacja → G | Siatka rekurencyjna. QWE, ASD, ZXC wybierają pole w kolejnych rzędach. Najmniejsze pole klika automatycznie |
| Spacja → P | Ustawienia QuickShell z Ferrisa lub Rofi |

W siatce Spacja → D pozwala wybrać dwuklik. Pojedynczy przebieg siatki obejmuje jeden ekran lub okno. Etykiety można wyświetlić na obu monitorach jednocześnie, z jednym wspólnym alfabetem. Kody nie są prefiksami innych kodów. Część długich kodów jest potrzebna na gęstych widokach, szczególnie przy pisaniu naprzemiennym.

W [Herdr](../integration/herdr/README.pl.md) wybierz etykietę adresu URL, ścieżki lub pola pisania w odpowiednim panelu. Widoczne linki terminala otwierają się przez natywny mechanizm Herdr i Plumbing. **Spacja → L** przydaje się przy linku podpisanym dowolnym tekstem, np. „Dokumentacja”.

**Spacja → A, Spacja → Y, kod** kopiuje adres spośród samych linków. Zamiast Y możesz użyć M, aby wysłać środkowy przycisk. **Spacja → Spacja** czyści filtr. W [Brave](../integration/brave/README.pl.md) opcjonalne rozszerzenie uzupełnia AT-SPI na stronach, potrafi znaleźć część elementów odsłanianych najechaniem i ponownie sprawdza cel przed kliknięciem.

## Pamięć etykiet

* **Stałe kody** korzystają z identyfikatora obiektu w danym oknie. Gdy aplikacja odtwarza drzewo, Takt używa roli i położenia względem najbliższych krawędzi okna. Kliknięcie zawsze korzysta ze świeżej geometrii. Każdy zakres, alfabet i filtr ma osobną historię. Przy wyczerpaniu kodów program rozwija gałąź lub przebudowuje zbyt głębokie drzewo.
* **Przypięcie** ma pierwszeństwo i jest oznaczone kreską. Kod musi pasować do alfabetu. Takt odrzuca konflikty prefiksów. Po restarcie przypięcie zależy od aplikacji, roli i przybliżonej pozycji. Przydatne dla stałych pasków, mniej pewne na przewijanych listach. W rozszerzeniu Brave dochodzi rozróżnienie witryn według origin.
* **Ułatwianie kodów** rozważa zmianę po 6, 18, 54 i 162 wyborach. Krótsze kody i początkowe litery każdej połowy alfabetu mają pierwszeństwo. Takt pomija odsyłacze, hasła, cele graficzne i przypięcia. Próbne podglądy i pomiary nie zwiększają liczników.
* W ustawieniach klawisz **I** otwiera **Zachowanie**. Tu można wyłączyć każdą z tych funkcji automatycznych, integrację z Brave, podświetlanie i wygaszanie. Tabela pokazuje ostatni pomiar z aktywnymi ustawieniami na wszystkich monitorach. Kliknij **Odśwież** po zmianie widoku.

## Ustawienia

Wybierz **Rofi → Takt — ustawienia** lub uruchom `takt settings`. Domyślnie działa preset **Ferris**, tryb **Auto**, zakres bieżącego monitora z górnym paskiem i filtr obrazu **Frazy**.

* Klawisze 1–5 wybierają Ferris, Dyskretny, Kontrast, Kontrolki lub Klasyczny. W zmienia źródło, F przełącza filtr obrazu, G wybiera siatkę.
* **Rozmieszczenie** przełączysz klawiszem R, a w odwrotnej kolejności przez Shift+R. Wybór zostaje przy zmianie presetu. Domyślne **Takt** centruje etykiety i po każdej literze ponownie dopasowuje je do pozostałych celów. **Róg · Vimium** kotwiczy je w lewym górnym rogu. **Mieszane** wyrównuje je do lewej przy szerokich elementach, centruje na ikonach i szuka miejsca z najmniejszą liczbą kolizji. W dwóch ostatnich układach pisanie nie przesuwa etykiet. Kliknięcie zawsze trafia w środek celu.
* **Równomiernie rozłóż pierwsze litery** ma osobną wartość dla układu mieszanego (domyślnie włączona, `mixed_reverse`). Takt i Róg współdzielą dotychczasowe ustawienie `reverse`. Układ można też sprawdzić jednorazowo przez `takt preview --layout mixed`, `corner` lub `classic`.
* Enter, P albo gest na Ferrisie otwiera próbę bez klikania. Esc zamyka próbę i przywraca edytor. S stosuje ustawienia do wylogowania. „Zapisz na stałe” zapisuje je w `~/.config/takt/config.json`. Polecenie `takt reset` usuwa wyłącznie wariant tymczasowy.
* **Auto** wykorzystuje najpierw dostępność. **AT-SPI** wyłącza pobieranie obrazu, również dla paska. **Obraz** wymusza segmentację. Filtry Frazy, Słowa i Kontrolki dotyczą wyłącznie obrazu.
* W JSON można dodatkowo wybrać `font`, stałe tło etykiety `color` w formacie `#RRGGBB` (pusty napis przywraca paletę) i listę `visual_apps` z nazwami klas Hyprlanda, dla których Auto ma pominąć API. Domyślna lista jest pusta.
* Przy każdym otwarciu klient czyta `desktop-theme/current/palette.json` oraz `desktop-style/current/style.json`. Zmiana motywu zachowuje konfigurację. Kolor liter dobierany jest do wypełnienia z kontrastem minimum 4,5:1. Styl ustawia promień i zgodę na animowany ruch.

## Jak powstają etykiety

1. Klient pyta Hyprland o monitory i okna. Uwzględnia bieżące przestrzenie robocze, okna pływające i zasłonięte obszary. Wszystkie punkty na końcu są w logicznych współrzędnych pulpitu.
2. Proces usługi ustala właścicieli połączeń AT-SPI z rejestru przy użyciu PID. Ramkę dopasowuje po rozmiarze, stanie i w razie potrzeby tytule. Przy remisie pozostawia to okno do segmentacji. Każde okno dostaje osobne połączenie. Równoległe odczyty mają wspólny termin końcowy, żeby opóźnienie nie rosło liniowo z liczbą aplikacji.
3. Najpierw wysyła zbiorcze GetMatches, następnie paczki zapytań o role i geometrię. Przy braku Collection przechodzi drzewo wszerz. Odróżnia kontrolki od etykiet tekstowych, uwzględnia SENSITIVE w GTK4 i sprawdza czynności nietypowych kontrolek przeglądarki. Używa współrzędnych względem okna z [AT-SPI Component](https://gnome.pages.gitlab.gnome.org/at-spi2-core/devel-docs/doc-org.a11y.atspi.Component.html). W [Chromium](https://chromium.googlesource.com/chromium/src/%2B/refs/heads/main/ui/accessibility/platform/ax_platform_node_auralinux.cc) na badanej konfiguracji obszar strony oraz pasek przeglądarki wymagały oddzielnych przeliczeń. Dla łamanych linków Takt sprawdza geometrię fragmentu tekstu.
4. Brak użytecznych celów uruchamia analizę widocznej części tego okna. Można zachować semantyczny pasek narzędzi i rozpoznać sam obszar roboczy, np. canvas. Pasek QuickShell to oddzielna warstwa. Przy kilku obszarach na monitorze jeden tymczasowy bufor obejmuje ich prostokąt ograniczający. Analiza pikseli dotyczy tylko wybranych fragmentów.
5. Detektor obrazu korzysta z pomysłów z trybu Segment w [Neru](https://github.com/y3owk1n/neru). Kod w Ruście łączy maskę krawędzi SSE2 na x86-64, składowe spójne, ocenę gęstości tekstury i ramek, grupowanie znaków oraz estymację szerokości znaków w terminalach. Informację o licencji zachowano w [LICENSE-Neru](../LICENSE-Neru).
6. Nakładka Wayland otrzymuje klawiaturę dopiero po aktywacji. Usługa filtruje spóźnione odpowiedzi. Przed wysłaniem zdarzeń wskaźnika sprawdza, czy klient i jego geometria w miejscu wyboru nadal pasują. Nie naciska przycisku przeciągania do czasu wyboru obu końców.

## Granice działania

AT-SPI nie gwarantuje listy wszystkich klikalnych punktów. Przeglądarka może całkowicie ukryć element. Pojedyncze brakujące linki między poprawnie rozpoznanymi elementami nie uruchamiają skanowania całej strony. Takt przeznacza łącznie 60 ms na AT-SPI. Rejestr może zająć do 28 ms, a równoległy odczyt okien do 46 ms. Herdr ma dodatkowe 36 ms na odrysowanie widoku. Takt przetwarza do 1000 wyników Collection lub 2000 odwiedzonych potomków przy przechodzeniu drzewa. Przy przeciążeniu lub bardzo długim dokumencie wynik może być niepełny. Odczyt akcji nietypowych elementów ma dodatkowy limit 128 kandydatów w ramach tego samego czasu.

Odczyt Herdr ma dodatkowe 36 ms na odświeżenie drzewa GPUI. Diagnostyka oznacza tę ścieżkę jako `herdr`. Pola `ctrl_click` przy etykietach terminala wskazują automatyczną obsługę linków.

Analiza obrazu może pominąć mały element albo wskazać zwykły tekst. Zmiana treści strony w miejscu, bez zmiany tytułu i geometrii okna, nie zawsze zostanie wykryta. W razie przewinięcia lub przebudowy interfejsu użyj Enter. Do precyzyjnego wskazania dowolnego miejsca służy Spacja → G.

## Diagnostyka i prywatność

Integracje rejestruje [moduł adapterów](../src/adapters.rs). Nowy adapter implementuje `Adapter` i trafia przed `Standard` w `REGISTRY`. Metody `supports` i `capabilities` określają dopasowanie i obsługiwane funkcje. `enrich` uzupełnia migawkę dostępności danego okna przed upływem terminu. `fallback` wskazuje fragmenty do rozpoznania z obrazu, a `refine` może zgrupować wykryte prostokąty. Zwrócenie `None` z `fallback` zachowuje standardowe reguły. Adaptery są kompilowane z programem.

```sh
takt status
takt adapters
takt memory
takt query --scope all --filter fields
takt profiles | jq .active
takt query --scope all | jq '.windows[] | {class,via,api,visual,regions,capture_error}'
takt query --scope window --strategy atspi
takt preview --scope screen --no-bar
takt cancel
```

Przy otwartej nakładce `query` zwraca jej aktualny wynik. Po jej zamknięciu wykonuje osobny pomiar bez wyświetlania. Wartości `collection` i `walk` oznaczają ścieżki dostępności. `no-provider` i `no-frame` oznaczają brak dostawcy lub ramki okna. `timeout` dotyczy jednego okna, `registry-timeout` przekroczenia czasu na odczyt rejestru, a `no-bus` problemów z dostępem do niego. Obie kolumny `api` i `visual` mogą mieć wartości dodatnie.

Usługa działa w prywatnej przestrzeni bubblewrap. Ma dostęp do gniazd Wayland, Hyprlanda, AT-SPI, Taktu oraz lokalnego łącznika Brave. Ma też dostęp do zapisu w jednym katalogu ustawień. Sieć, pozostałe pliki użytkownika i surowe urządzenia wejściowe są poza tą przestrzenią. Tytuły służą do dopasowania okien w pamięci. Raport pomija teksty, tytuły i adresy. Program nie zapisuje zrzutów.

Plik `~/.local/state/takt/preferences/bindings.json` (0600) przechowuje przypięte litery, skróty identyfikatorów i maksymalnie 2048 liczników. Polecenia `takt forget usage` i `takt forget pins` kasują odpowiednio liczniki lub przypięcia. `takt memory` pokazuje stan bez odczytu treści okien. **Spacja → Y** przekazuje wybrany tekst do `wl-copy`, więc może pojawić się w historii schowka.

Przy aktywnej integracji z Herdr poza sandboxem działa też `takt herdr-relay`. Na żądanie sprawdza widoczne nakładki i zleca modowi odświeżenie. Ctrl + klik wymaga protokołu Wayland `zwp_virtual_keyboard_v1`. Szczegóły, testy i cofanie zmian opisuje [instrukcja Herdr](../integration/herdr/README.pl.md).

## Budowanie i integracja

Zestaw sprawdzony na Arch Linux, Hyprlandzie 0.57.2 i Rust 1.99. Potrzebne są Cargo, narzędzia kompilacyjne, pkgconf, Cairo, libsystemd, Wayland, AT-SPI i protokoły wlr-layer-shell, wlr-virtual-pointer oraz wlr-screencopy. Usługa używa też bash, gdbus, gsettings i bubblewrap.

```sh
cargo build --locked --release
cargo test --locked --release
cargo clippy --locked --all-targets -- -D warnings
python3 tests/themes.py
python3 benchmarks/replay.py
tests/wayland.sh
tests/wayland.sh --herdr
tests/wayland.sh --brave-base
tests/wayland.sh --brave
```

Test motywów korzysta z lokalnych źródeł TOML, prywatnego katalogu tymczasowego i testowego gniazda. Testy Wayland wymagają Sway, karty renderującej DRM, GCC, libxkbcommon, PyGObject, GTK3 i wl-clipboard. Można podać `SWAY_PREFIX` wskazujący katalog z bin/sway i lib oraz `RENDER_NODE`. Test tworzy odizolowane kompozytory, urządzenie testowe i jednorazowe okna. Nie używa bieżącego pulpitu.
