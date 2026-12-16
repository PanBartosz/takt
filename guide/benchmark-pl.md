# Takt i Neru na tej samej maszynie

Pomiar z 16 grudnia 2026 r. na Arch Linux, Hyprland 0.57.2, 3840 × 2160, skala 5/3. Porównuję Takt w trybie Auto z lokalnym Neru z poprawkami do segmentacji (85d2cd1, segment/compact). Oba programy działały już w tle. Dla Neru wywoływałem bezpośrednio binarkę, bez czasu potrzebnego na skrypt pulpitu.

## Od klawisza do widocznej zmiany

| Widok | Mediana Neru | Mediana Takt | p90 Neru | p90 Takt |
|---|---:|---:|---:|---:|
| GTK, dostępność włączona | 124,6 ms | 36,1 ms | 126,8 ms | 58,6 ms |
| Brave, dokumentacja Neru | 124,9 ms | 59,9 ms | 126,3 ms | 61,3 ms |
| GTK bez dostawcy AT-SPI | 107,5 ms | 76,6 ms | 126,6 ms | 81,3 ms |

Wirtualna klawiatura w prywatnym kompozytorze uruchamiała oba programy skrótami Hyprlanda. Mierzyłem czas do pierwszej widocznej zmiany pikseli w stałym obszarze z etykietami. Przed każdą serią sprawdzałem stabilność obrazu. Po jednej rozgrzewce zebrałem po 13 pomiarów, zmieniając kolejność co parę. W obu przypadkach wynik zawiera narzut odczytu pikseli przez grim i zależy od rytmu odświeżania. Nie jest to pomiar sprzętowy opóźnienia wyświetlacza.

## Pokrycie i koszt zapytania

| Zestaw | Cele | Trafione Neru | Trafione Takt | Etykiety Neru | Etykiety Takt | Nadmiarowe trafienia Neru | Nadmiarowe trafienia Takt |
|---|---:|---:|---:|---:|---:|---:|---:|
| 10 stron | 670 | 637 | 669 | 2032 | 960 | 241 | 8 |
| 10 aplikacji | 533 | 407 | 530 | 1496 | 675 | 154 | 32 |
| Razem | 1203 | 1044 | 1199 | 3528 | 1635 | 395 | 40 |

**Trafienie** oznacza, że co najmniej jeden punkt kliknięcia wypada w prostokącie kontrolnym. Kolejny punkt w tej samej kontrolce liczę jako nadmiarowy. Element może mieć kilka prostokątów, np. łamany link. Wszystkie etykiety liczę dla całego okna, a trafienia w Brave dla treści strony. Nie każdy dodatkowy punkt jest błędem. Część prowadzi do paska aplikacji lub elementów nieuwzględnionych w zestawie.

Czasy w ostatnich dwóch kolumnach to mediany siedmiu zapytań CLI w **ms** dla widoku, łącznie z IPC i JSON, bez wyświetlania. Jedna dodatkowa para rozgrzewała programy. Mediana z 20 median wyniosła 49,6 ms w Neru i 12,8 ms w Takcie.

| Widok | Cele | Trafione Neru | Trafione Takt | Etykiety Neru | Etykiety Takt | ms Neru | ms Takt |
|---|---:|---:|---:|---:|---:|---:|---:|
| [Dokumentacja Neru](https://neru.kylewong.my/guide/using-neru/) | 34 | 34 | 34 | 131 | 66 | 54.8 | 13.1 |
| [GitHub · Neru](https://github.com/y3owk1n/neru) | 101 | 101 | 101 | 248 | 139 | 49.2 | 21.2 |
| [Wikipedia PL](https://pl.wikipedia.org/wiki/Klawiatura_komputerowa) | 44 | 43 | 43 | 175 | 75 | 64.7 | 14.3 |
| [MDN · CSS](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/display) | 56 | 55 | 56 | 233 | 111 | 58.8 | 52.3 |
| [Arch Linux](https://archlinux.org/) | 71 | 71 | 71 | 221 | 92 | 50.3 | 12.5 |
| [Books to Scrape](https://books.toscrape.com/) | 67 | 67 | 67 | 180 | 88 | 47.7 | 14.4 |
| [Python · pathlib](https://docs.python.org/3/library/pathlib.html) | 51 | 50 | 51 | 175 | 73 | 47.3 | 42.5 |
| [Hacker News](https://news.ycombinator.com/) | 190 | 161 | 190 | 316 | 211 | 48.0 | 22.2 |
| [KDE · Plasma](https://kde.org/plasma-desktop/) | 14 | 13 | 14 | 194 | 36 | 45.6 | 7.5 |
| [The Rust Book](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html) | 42 | 42 | 42 | 159 | 69 | 49.3 | 16.0 |
| Dolphin | 24 | 24 | 24 | 62 | 33 | 49.6 | 6.3 |
| Pliki GNOME | 23 | 23 | 23 | 69 | 27 | 47.3 | 10.3 |
| Okular | 20 | 20 | 20 | 111 | 40 | 49.5 | 5.8 |
| Code OSS | 47 | 46 | 47 | 601 | 87 | 62.0 | 10.0 |
| Menedżer archiwów | 11 | 11 | 11 | 23 | 17 | 49.7 | 15.7 |
| Inkscape | 196 | 85 | 196 | 186 | 226 | 60.9 | 33.5 |
| LibreOffice Writer | 78 | 68 | 78 | 140 | 91 | 79.0 | 9.3 |
| Firefox | 35 | 35 | 34 | 100 | 40 | 55.9 | 7.5 |
| GIMP | 88 | 84 | 86 | 181 | 96 | 46.3 | 8.5 |
| Transmission | 11 | 11 | 11 | 23 | 18 | 45.0 | 4.5 |

Do obliczeń służą [prostokąty i surowe czasy](../benchmarks/measurements.json). Polecenie `python3 benchmarks/replay.py` odtwarza tabelę offline.

### Co sprawdziłem

* Testy wykonałem w osobnej sesji D-Bus i Hyprlanda pod zagnieżdżonym Sway, z pustymi profilami aplikacji i testowymi plikami. Dla Brave użyłem Playwright, Waylanda i flagi `--force-renderer-accessibility`. Dokumentację Neru wczytałem z lokalnej kopii z zatrzymanym filmem. Treść części publicznych stron zmieniała się między seriami, dlatego tabela opisuje ostatni kompletny przebieg.
* W przeglądarce porównałem punkty z widocznymi prostokątami DOM linków, przycisków, wybranych ról ARIA, pól i elementów edytowalnych. Sprawdziłem środek prostokąta przez `elementFromPoint`, pomijając zakryte, wyłączone i wystające poza widok fragmenty. Dla aplikacji użyłem oddzielnego odczytu libatspi z PyGObject, ograniczonego do widocznych, aktywnych kontrolek, po odrzuceniu dużych kontenerów i korekcie geometrii Code i Writera. Uzupełniłem go o 13 pól plików w Nautilusie. Ten drugi wzorzec korzysta z tego samego źródła danych co Takt, więc nie obejmuje wszystkich faktycznych kontrolek.
* W osobnej próbie sygnał z klawiatury przez nakładkę i wirtualny wskaźnik wywołał 16 z 16 oczekiwanych zdarzeń kliknięcia w Brave. Test obejmował dokumentację Neru, Wikipedię, dokumentację Pythona i Arch Linux. Przechwytywałem zdarzenie w stronie i blokowałem nawigację. Przetestowałem też zwykłe kliknięcia w dwóch oknach GTK, różne przyciski, dwuklik, anulowanie, zmianę monitora, przewijanie, siatkę i przeciąganie między dwoma wyjściami.
* W 56 szybkich sekwencjach Insert → Spacja → S tryb przewijania uruchomił się 56 razy. Wirtualna klawiatura zastępowała fizycznego Ferrisa. Próba z zatrzymanym procesem GTK potwierdziła lokalny fallback przy zachowaniu 12 dostępnych przycisków w oknie obok. Przykład z niestandardowymi elementami HTML i płótnem pozwolił sprawdzić w jednym oknie dwie sekcje z akcją click oraz dwa cele rozpoznane po kształcie.
* Test w rzeczywistej sesji korzystał z podglądu bez kliknięć. W końcowej serii Takt zgłosił pierwszą klatkę po 36 ms dla okna, 47–52 ms dla jednego monitora i 87 ms dla obu monitorów 4K. Pomiar biegnie od odbioru żądania przez usługę do zdarzenia klatki Waylanda, więc nie należy go porównywać bezpośrednio z pierwszą tabelą.

### Gdzie nadal może się pomylić

W teście hybrydowym Takt pominął „edytuj wstęp” na Wikipedii, zamknięcie karty w Firefoksie i dwa pola „go-down” w GIMP-ie. W Writerze pozostają nakładające się cele. W Inkscape liczba etykiet wzrosła o 40 przy 111 dodatkowo trafionych kontrolkach.

Osobna próba samego detektora wizualnego na 20 starszych kadrach wykazała **1050/1255** trafień Taktu i **1080/1255** Neru. Takt dał 2615 etykiet, Neru 3304. Mediana czasów analizy pikseli wyniosła odpowiednio ok. 1,8 i 12,3 ms. To inny zestaw, z szerszą listą referencyjną. Wykorzystałem go również do strojenia heurystyk. Obraz bywa mniej dokładny, szczególnie przy sąsiadujących linkach w jednym wierszu. Na dodatkowym kadrze Herdr segmentacja dała 166 etykiet wobec 304 w dopracowanym Neru i 464 w pierwotnym trybie fraz. Dla tego kadru nie ma niezależnej mapy prawidłowych kliknięć. Prywatnego zrzutu nie dołączyłem do raportu.
