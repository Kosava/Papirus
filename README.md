# Papirus

**PDF pregledač za Linux sa interfejsom na srpskom.** Otvori knjigu i beleške u zasebnim tabovima, prati linkove kroz dokument i nastavi čitanje tamo gde si stao.

Papirus je inspirisan SumatraPDF-om. Napisan je u Rustu, koristi [Slint](https://slint.dev/) za interfejs i [PDFium](https://pdfium.googlesource.com/pdfium/) za prikaz dokumenata.

## Čitanje i rad sa dokumentima

- **Prikaz** — neprekidno skrolovanje, dve strane uporedo ili knjiga sa izdvojenom naslovnicom. Zum od 10% do 400%, uklapanje po širini ili celoj strani i rotacija u oba smera.
- **Navigacija** — sadržaj dokumenta, interni i spoljašnji linkovi, istorija skokova i pretraga sa istaknutim rezultatima.
- **Tekst** — dvoklik bira reč, prevlačenje bira tekst preko više strana. Pretraga i kopiranje zahtevaju tekstualni sloj u PDF-u.
- **Radni prostor** — tabovi, svetla i tamna tema, ceo ekran i automatsko skrolovanje držanjem srednjeg tastera miša.
- **Dokumenti** — otvaranje uz lozinku i štampa preko CUPS-a sa izborom strana, broja kopija i obostranog štampanja.

Papirus pamti putanje, položaj i zum za najviše 30 dokumenata u `$XDG_CONFIG_HOME/papirus/recent.tsv` (obično `~/.config/papirus/recent.tsv`). Za brisanje istorije zatvori Papirus i ukloni taj fajl. Rotacija važi samo tokom pregleda.

## Pokretanje iz izvornog koda

Potreban je aktuelni stabilni Rust sa Cargo alatom, sistemski alati za kompajliranje i PDFium za tvoju arhitekturu.

```sh
git clone https://github.com/Kosava/Papirus.git
cd Papirus
cargo build --release --locked
```

Papirus prvo traži `libpdfium.so` pored izvršnog fajla, zatim među sistemskim bibliotekama. Ako biblioteku nemaš na sistemu, preuzmi odgovarajuću arhivu sa [PDFium binaries](https://github.com/bblanchon/pdfium-binaries/releases), raspakuj je i kopiraj biblioteku iz direktorijuma `lib/` u `target/release/`.

```sh
./target/release/papirus
./target/release/papirus "Moja knjiga.pdf"
```

### Arch Linux (x86_64)

Iz korena projekta, uz instalirane `base-devel` i Rust, pokreni izgradnju u odvojenom direktorijumu. Tako radni direktorijum alata `makepkg` ostaje odvojen od Rust izvora u `src/`.

```sh
BUILDDIR="$(mktemp -d)" makepkg -si
papirus "Moja knjiga.pdf"
```

Paket uključuje PDFium. Trenutni PKGBUILD preskače proveru kontrolne sume te arhive. Za štampu su potrebni CUPS i podešen štampač, a za spoljašnje linkove `xdg-open` iz paketa `xdg-utils`.

## Prečice

| Prečica | Radnja |
|---|---|
| Ctrl+O | Otvori fajl |
| Ctrl+F | Pretraga (Enter = sledeći, Esc = zatvori) |
| F3 / Shift+F3 | Sledeći / prethodni pogodak |
| Ctrl+G | Idi na stranu |
| + / − , Ctrl+točkić | Zum |
| Ctrl+C / Ctrl+A | Kopiraj selektovani tekst / selektuj sve |
| Alt+← / Alt+→ | Nazad / napred posle skoka preko linka ili sadržaja |
| Esc | Ukloni selekciju i pretragu |
| Ctrl+Tab / Ctrl+Shift+Tab, Ctrl+PgDn / PgUp | Sledeći / prethodni tab |
| Ctrl+W | Zatvori tab |
| D | Raspored: 1 strana → 2 strane → knjiga |
| Ctrl+P | Štampa (potreban `cups`, komanda `lp`) |
| R / Shift+R | Rotiraj udesno / ulevo (ne pamti se pri zatvaranju) |
| Ctrl+1 | Stvarna veličina (100%) |
| Ctrl+2 ili Ctrl+0 | Cela strana |
| Ctrl+3 | Širina strane |
| PageUp / PageDown / Space | Skrol za ekran |
| ↑ / ↓ | Skrol za malo |
| ← / → ili p / n | Prethodna / sledeća strana |
| Home / End | Prva / poslednja strana |
| F11 | Ceo ekran |
| F12 | Sakrij / prikaži sadržaj |

## Razvoj i testiranje

```sh
cargo fmt --check
cargo test --locked
cargo test --locked renderer::tests
```

Jedinični testovi rade bez grafičke sesije, instaliranog PDFium-a i štampača. Za prijavljenu grešku prvo dodaj test koji je reprodukuje, zatim proveri da prolazi uz ispravku. Primer je `includes_left_page_after_jump` u [renderer.rs](src/renderer.rs).

| Deo programa | Fajlovi |
|---|---|
| Pokretanje, stanje i komande | `src/main.rs`, `src/app.rs` |
| Pozadinska obrada PDF-a i slike strana | `src/document.rs`, `src/renderer.rs` |
| Raspored, zum i kretanje | `src/layout.rs`, `src/navigation.rs` |
| Tekst i pretraga | `src/selection.rs`, `src/search.rs` |
| Tabovi, istorija dokumenata i štampa | `src/tabs.rs`, `src/session.rs`, `src/printing.rs` |
| Interfejs | `ui/app.slint` |

Pogledaj [plan razvoja](TODO.md) ili [prijavi problem](https://github.com/Kosava/Papirus/issues). Navedi distribuciju, verziju programa, korake za reprodukciju i očekivani rezultat. Primer PDF-a priloži samo ako ga smeš javno podeliti.

## Licenca

Izvorni kod Papirusa je pod [MIT licencom](LICENSE). PDFium i druge zavisnosti imaju sopstvene licence.
