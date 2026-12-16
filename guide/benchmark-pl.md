# Jak Takt wypada na tle Neru, Hints i wl-kbptr?

**17 grudnia 2026** · [Interaktywne porównanie](https://panbartosz.github.io/takt/benchmarks.html) · [Pełna metodyka i tabele](../BENCHMARK.md) · [Powtórzenie pomiarów](../benchmarks/lab/README.md)

Na [stronie dokumentacji Neru](https://panbartosz.github.io/takt/benchmarks.html?set=web&view=web-neru&vs=segment#map) zarówno Takt Auto, jak i Neru Segment trafiły we wszystkie 37 sprawdzanych elementów. W całym oknie Takt zaproponował **63 punkty**, a Neru **290**. Na mapie widać, jak w drugim przypadku punkty układają się wzdłuż wierszy tekstu. Im więcej takich punktów dostaje etykiety, tym trudniej wypatrzeć właściwą i tym więcej może być długich kodów.

## Po co łączyć metody?

Menedżer plików może udostępnić przez AT-SPI, czyli interfejs dostępności Linuksa, położenie całego pliku wraz z ikoną i nazwą. Inna aplikacja potrafi sama narysować całą zawartość okna i udostępnić jedynie pasek narzędzi. Takt Auto wykorzystuje informacje z każdego okna niezależnie. Potrafi zachować przyciski z paska i poszukać pozostałych elementów w obrazie poniżej. Wszystkie trafiają do jednego zestawu etykiet.

- W [Menedżerze archiwów](https://panbartosz.github.io/takt/benchmarks.html?set=apps&view=apps-archiver&vs=api#map) samo AT-SPI pominęło wiersz „Documents”. Auto dodało sześć punktów. Jeden trafił we wspomniany wiersz, pięć w już pokryte elementy.
- W Inkscape i na stronie MDN analiza obrazu dodała punkty bez poprawy wyniku na sprawdzanych elementach. W pozostałych 17 widokach Auto zwróciło wyłącznie punkty z AT-SPI. Dlatego w całej próbie samo AT-SPI osiągnęło 791/801, a Auto 792/801.
- W osobnym [teście dwóch okien](https://panbartosz.github.io/takt/#how) uruchomiliśmy tę samą aplikację GTK dwa razy, w jednym oknie wyłączając dostępność. Samo AT-SPI znalazło 12 z 24 przycisków, analiza obrazu wszystkie 24 przy 30 kandydatach, a Auto wszystkie 24 przy 28 kandydatach. W trybie Auto wirtualna klawiatura wpisała kody, na zmianę w obu oknach. GTK potwierdziło **24 poprawne kliknięcia na 24 próby**.

Za wybór detektora odpowiada `strategy=auto`. Osobne ustawienie `layout=mixed` dotyczy rozmieszczenia etykiet.

## Główny pomiar

Arch Linux, Hyprland 0.57.2, Ryzen AI MAX+ 395, 3840 × 2160, skala 5/3. Każdy program dostał ten sam widok aktywnego okna z czystym profilem. W Brave 1.101.63 była włączona dostępność. Przeglądarka działała bez rozszerzenia Taktu.

| Tryb | Trafione cele | Punkty | Powtórzenia | Mediana zapytania |
|---|---:|---:|---:|---:|
| **Takt 0.2.0 Auto** | **792 / 801** | **1 632** | **15** | **13,08 ms** |
| [Neru 1.64.0](https://github.com/y3owk1n/neru/releases/tag/v1.64.0) AXTree | 193 / 801 | 1 547 | 73 | 28,25 ms |
| Neru Segment | 777 / 801 | 5 484 | 1 170 | 54,32 ms |
| [Hints 0.1.1](https://github.com/AlfredoSequeida/hints/releases/tag/0.1.1) | 212 / 801 | 2 602 | 112 | — |
| [wl-kbptr 0.4.1](https://github.com/moverest/wl-kbptr/releases/tag/v0.4.1) Detect | 796 / 801 | 6 112 | 1 302 | — |
| Takt AT-SPI | 791 / 801 | 1 582 | 10 | 12,36 ms |
| Takt Visual | 738 / 801 | 2 546 | 282 | 19,90 ms |
| Neru Contour | 729 / 801 | 4 912 | 940 | 55,96 ms |
| Neru Vision | 542 / 801 | 1 567 | 108 | 399,57 ms |

**Auto zwróciło o 70,2% mniej punktów od Neru Segment i objęło o 15 celów więcej.** Duże strony mają jednak większy wpływ na wynik. Kiedy każdy widok liczy się tak samo, średnie pokrycie wynosi 96,55% dla Auto i 96,78% dla Segment. W [samych aplikacjach](https://panbartosz.github.io/takt/benchmarks.html?set=apps) najlepiej wypadł wl-kbptr, który trafił w 119 ze 120 wybranych elementów. Neru Segment trafiło w 115, Takt Auto w 112.

## Dlaczego sprawdziliśmy też skalę 100%?

Przy skali 166,7% część punktów z Neru AXTree i Hints była przesunięta, niekiedy poza okno. Na stronach wyniki wyniosły odpowiednio 102 i 104 na 681 celów. [Powtórzyliśmy pomiar przy 100%](https://panbartosz.github.io/takt/benchmarks.html?set=scale1), zachowując rozmiar logiczny pulpitu 2304 × 1296. Oba narzędzia trafiły wtedy w **667 z 681** elementów, a Takt Auto w **680 z 681** przy obu skalach. Przesunięcie sugeruje różnice w jednostkach współrzędnych. Nie ustaliliśmy, czy końcowa nakładka każdego programu je kompensuje. Nie stosowaliśmy ręcznych korekt.

## Jak odczytywać tabelę?

Na 10 stronach porównaliśmy środki zwróconych prostokątów z położeniem widocznych elementów według przeglądarki. W 10 aplikacjach ręcznie zaznaczyliśmy po 12 celów przed obliczeniem wyników. Trafienie oznacza przynajmniej jeden środek wewnątrz celu, a powtórzenie to kolejny środek wewnątrz tego samego celu. Liczba punktów dotyczy całego okna, włącznie z paskiem przeglądarki. Poza próbką także są użyteczne elementy.

To test geometrii na jednym komputerze. Programy mogą jeszcze przesunąć lub odfiltrować etykiety. Kliknięcia weryfikowaliśmy tylko w osobnym teście GTK. Czas obejmuje wywołanie polecenia i odbiór wyniku od działającego już procesu. Dla każdego widoku liczyliśmy medianę z pięciu pomiarów po rozgrzewce, potem medianę dla grupy widoków. Rysowanie nakładki jest poza pomiarem. W Hints i wl-kbptr pobieraliśmy dane bezpośrednio z detektorów, więc ich czasy nie byłyby porównywalne.

Polecenie `python3 benchmarks/replay.py` przelicza wyniki lokalnie na podstawie [zapisanych prostokątów i czasów](../benchmarks/measurements.json).
