# Herdr w Takcie

Ten opis dotyczy modów autora. Publiczna paczka nie zawiera prywatnego pliku `roles.patch`.

Integracja dla układu `personal`, jego modów i Plumbing. Sprawdzona na Herdr-app 0.1.21 na Waylandzie. Aplikacja i jej wbudowane mody pozostają oryginalne.

## Użycie

Wybierz w Takcie tryb **Auto** i etykiety. Przytrzymaj Backspace i naciśnij I na Ferrisie, czyli Insert. Wpisz litery celu.

| Cel | Jak go wybrać |
|---|---|
| Karta, agent, folder, przycisk, element listy, okno dialogowe | Wpisz etykietę widocznej kontrolki. W oknie dialogowym własnego moda etykiety dotyczą jego zawartości. |
| Pisanie do agenta lub w powłoce | Wybierz etykietę przy wierszu wprowadzania w odpowiednim panelu. Możesz też kliknąć nagłówek panelu, by go uaktywnić. |
| Adres, ścieżka, odwołanie do innego terminala w widocznym tekście | Wybierz etykietę. Takt wysyła Ctrl + klik. Herdr ustala właściwe okno, maszynę, adres lub pozycję w pliku i uruchamia swój mechanizm obsługi linków, w tym Plumbing. |
| Odsyłacz OSC 8 podpisany np. „Dokumentacja” | Po włączeniu etykiet naciśnij Spację, potem L i wybierz słowo z podpisu. W tym trybie także zwykłe słowa dostają etykiety. Spacja i kolejna Spacja przywracają zwykłe klikanie. |
| Przycisk widoczny dopiero po najechaniu | Wybierz Spacja → H i etykietę nagłówka. Otwórz Takt ponownie po pojawieniu się ikon. |
| Widok po przewinięciu lub zmianie treści | Enter ponownie odczytuje położenia. Spacja → G pozwala ręcznie wskazać punkt. |

## Jak to działa

- `roles.patch` dodaje role GPUI do kontrolek i obszarów przewijania w modach użytkownika. Przyciski, zakładki, listy i pola wejściowe trafiają z GPUI przez AccessKit do AT-SPI. `src/ax/gpui.rs` odczytuje drzewo, ogranicza obiekty do widocznej części listy i wybiera bieżące okno dialogowe. Uwzględnia pływającą maskotkę.
- Dwa moduły w `personal-pane` opisują terminal. Na żądanie `takt.js` odczytuje widoczne wiersze z `terminalRows`. `terminal.js` przelicza kolumny komórek, znaki dwukolumnowe, zawijanie, skalę monitora, powiększenie, marginesy i przewinięcie. Niewidoczne elementy GPUI przekazują geometrię przez AT-SPI. Odbiorcą kliknięcia pozostaje Herdr.
- Helper `takt herdr-relay` działa w tej samej usłudze systemd poza bubblewrap. Lokalny klient przekazuje na prywatnym gnieździe trzy bajty określające skalę i tryb. Helper wywołuje wyłącznie `herdr-app status` i polecenia odświeżenia `personal-pane.takt-…`. Każdy odczyt terminali ma numer wspólny dla wszystkich paneli. Dodatkowe odświeżenia GPUI są ograniczone do kilku klatek, żeby animacje nie usuwały węzłów z AccessKit w trakcie odczytu.
- Proces w sandboxie nie dostaje gniazda sterowania Herdr. Mod nie zapisuje tekstu terminala do stanu współdzielonego ani nie umieszcza go w nazwach dostępności. Takt nie kopiuje adresu do schowka. Dla linków terminala porównuje przed kliknięciem geometrię ze świeżym odczytem. Zmiana treści w identycznym prostokącie może pozostać niezauważona.

## Granice

Herdr nie udostępnia adresu OSC 8 w komórkach zwracanych przez API. Zwykły tryb rozpoznaje widoczne adresy i typowe nazwy plików. Nazwa pliku bez ścieżki może być zwykłym tekstem. Pozycja wprowadzania w terminalu jest oszacowana na podstawie znaku zachęty i ostatniego wiersza tekstu. Kliknięcie tego miejsca uaktywnia panel. Herdr decyduje, czy kliknięcie zmienia pozycję kursora.

Geometrię terminala skalibrowano dla JetBrains Mono i jego wariantu Nerd Font. Przy innej rodzinie, tekście RTL, niespójnej geometrii lub niedostępnym API w trybie Auto pozostaje analiza obrazu. Korzystają z niej również nieopisane obszary, np. wbudowane panele Pliki i Zmiany oraz niektóre widoki Markdown. W menu „+” Takt grupuje wykryte fragmenty według wierszy. To oszacowanie zależy od układu menu. Tryb AT-SPI wyłącza analizę obrazu.

## Konserwacja

Uruchamiaj polecenia z katalogu repozytorium Taktu. Potrzebny jest GNU patch. Instalator domyślnie wykonuje próbę. Używa źródeł z `HERDR_APP_HOME` lub `~/.config/herdr-app`, w tym dowiązań do modów Plumbing. Przed zapisem sprawdza poprawki na prywatnych kopiach i wykonuje kopię zmienianych plików w `~/.local/state/takt/before-herdr-…`. W razie konfliktu sprawdź wskazany plik. Modów systemowych nie trzeba kopiować.

```sh
python3 integration/herdr/install.py
python3 integration/herdr/install.py --apply
herdr-app status | jq '{layout,overlays,errors}'
takt query --scope all | jq '.windows[] | select(.class=="herdr-app")'
```

Przy pierwszej instalacji lub zmianie binarki zaktualizuj też Takt i `integration/sandbox` według [instrukcji głównej](../../README.md), następnie zrestartuj `takt.service` użytkownika. Herdr sam wczytuje zmiany JS.

```sh
cargo test --locked --release
node --test tests/herdr.mjs
python3 tests/herdr-install.py
tests/wayland.sh --herdr
```

Ostatni test korzysta z osobnego pulpitu, profilu, magistrali AT-SPI i wirtualnego wejścia. Przechwytuje wyłącznie syntetyczne odsyłacze z testowego terminala. Wymaga działającego środowiska opisanego w głównym README, lokalnych modów z adapterem oraz instalacji Herdr-app i herdr-core w katalogu użytkownika.

Aby wycofać integrację z modów, sprawdź wynik `python3 integration/herdr/install.py --remove`. Zastosowanie wymaga `--remove --apply`. Po wycofaniu wystarczy `systemctl --user restart takt.service`, by helper nie był ponownie uruchamiany.
