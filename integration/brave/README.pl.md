# Takt w Brave

Opcjonalne uzupełnienie trybu **Auto**. Pasek adresu i karty pozostają w AT-SPI. W widocznym dokumencie Takt może dodać elementy z DOM, sprawdzić, co znajduje się pod punktem kliknięcia, i pominąć część niewidocznych lub przykrytych kontrolek.

## Jak używać

1. Po instalacji zakończ wszystkie procesy Brave i uruchom przeglądarkę zwykłym skrótem. Nie trzeba zamykać kart w trakcie pracy nad instalacją.
2. W ustawieniach Taktu wybierz **Auto** i **Zachowanie**. Na stronie HTTP lub HTTPS przy włączonym rozszerzeniu zobaczysz `brave-dom`. Samo „rozszerzenie połączone” potwierdza jedynie dostępność łącznika. Można go ponownie nawiązać przyciskiem rozszerzenia.
3. Po wywołaniu Taktu użyj **Spacja → A** dla linków. Kolejna **Spacja → Y** pozwala skopiować URL, a **Spacja → M** wysyła środkowy przycisk. O zachowaniu decyduje strona i przeglądarka.
4. **Spacja → H** pokazuje także część obszarów wykrytych na podstawie reguł CSS z `:hover`. Wybierz kod, poczekaj na pojawienie się przycisku i ponownie uruchom Takt. Po najechaniu skan może zaczekać do około 19 ms na odświeżenie stanu strony.

## Instalacja i wycofanie

Wymaga wersji Taktu z poleceniem `browser-host`, binarki w `~/.local/bin`, skryptu `integration/sandbox` i pakietu Brave, którego launcher obsługuje `~/.config/brave-flags.conf`. Uruchom w katalogu źródłowym Taktu.

```sh
python3 integration/brave/install.py
python3 integration/brave/install.py --apply
takt memory
takt query --scope all | jq '.windows[] | select(.class=="brave-browser") | {via,api,visual}'
```

Pierwsza komenda pokazuje ścieżki planowanych zmian. Druga instaluje pliki rozszerzenia w `~/.local/share/takt/brave`, skrypt `brave-host` obok tego katalogu i manifest hosta w katalogu użytkownika Brave. Dodaje do flag jedną linię `--load-extension` i zachowuje pierwotny plik w `~/.local/state/takt/before-browser`. Przy kolizji z inną flagą instalacja zostaje przerwana.

Wyłączenie opcji **Uzupełniaj dane dostępności w Brave** zatrzymuje zapytania Taktu do rozszerzenia. Aby przestać wczytywać rozszerzenie przy starcie, wykonaj `python3 integration/brave/install.py --remove-launch --apply`, następnie przy dogodnej okazji zamknij i uruchom Brave. Polecenie usuwa z flag wyłącznie wpis Taktu i zachowuje pliki instalacji.

## Zakres i dane

[Skrypt treści](https://developer.chrome.com/docs/extensions/develop/concepts/content-scripts) działa w izolowanym środowisku widocznej strony HTTP(S). Ma dostęp do jej DOM. Rozszerzenie korzysta z [Native Messaging](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging). Host przyjmuje wyłącznie identyfikator tego rozszerzenia. Takt porównuje skrót tytułu i wymiary dokumentu z AT-SPI. Tylko jedno pasujące okno może dostarczyć dane. Odczyt jest ograniczony czasowo.

Skan przekazuje identyfikatory węzłów, skrót origin, role i geometrię. Nie ma nasłuchiwania klawiszy, stałego obserwowania zmian DOM ani połączeń z usługami zewnętrznymi. Przy kliknięciu rozszerzenie weryfikuje aktywną kartę, dokument, węzeł, rolę, adres odsyłacza i punkt pod kursorem. Utrata celu anuluje akcję. Tylko żądanie kopiowania może zwrócić tekst, obejmujący URL lub podpis wybranej kontrolki. Wartości pól formularza są pomijane.

Obowiązują ograniczenia dotyczące stron wewnętrznych, trybu prywatnego, ramek, zamkniętego Shadow DOM, reguł CSS z innych domen i niestandardowych widoków. Jeśli Takt nie ustali zgodności strony z oknem, pozostawia standardowy odczyt dostępności. Przy aktywnej nakładce Enter wymusza odświeżenie.

## Powtarzalny test

`tests/wayland.sh --brave-base` uruchamia czysty profil. `tests/wayland.sh --brave` instaluje integrację w osobnym profilu przez ten sam instalator i porównuje tryby AT-SPI oraz Auto. Oba testy używają lokalnej strony w odizolowanej sieci. Na zestawie 16 elementów jest 10 widocznych celów. Test sprawdza poprawność kliknięcia, schowka, wybudzenia przycisku przez najechanie, anulowania nieaktualnego kodu i izolacji przypięć na dwóch stronach o tym samym tytule i układzie. Wynik dotyczy tej strony testowej.
