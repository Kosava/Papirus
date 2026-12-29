# Papirus

**PDF pregledač za Linux sa interfejsom na srpskom.** Otvori knjigu i beleške u zasebnim tabovima, prati linkove kroz dokument i nastavi čitanje tamo gde si stao.

Papirus je inspirisan SumatraPDF-om. Napisan je u Rustu, koristi [Slint](https://slint.dev/) za interfejs i [PDFium](https://pdfium.googlesource.com/pdfium/) za prikaz dokumenata.

## Čitanje i rad sa dokumentima

Pretraga prikazuje pogotke dok obrađuje ostatak dokumenta. Oznaka `2/5…` znači da je izabran drugi od pet do sada pronađenih rezultata. Kada pretraga završi, tri tačke nestaju.

- **Prikaz** — neprekidno skrolovanje, dve strane uporedo ili knjiga sa izdvojenom naslovnicom. Zum od 10% do 400%, uklapanje po širini ili celoj strani i rotacija u oba smera.
- **Navigacija** — sadržaj dokumenta, interni i spoljašnji linkovi, istorija skokova i pretraga sa istaknutim rezultatima.
- **Tekst** — dvoklik bira reč, prevlačenje bira tekst preko više strana. Pretraga i kopiranje zahtevaju tekstualni sloj u PDF-u.
- **Radni prostor** — tabovi, svetla i tamna tema, ceo ekran i automatsko skrolovanje držanjem srednjeg tastera miša.
- **Dokumenti** — otvaranje uz lozinku i štampa preko CUPS-a sa izborom strana, broja kopija i obostranog štampanja.

Papirus pamti putanje, položaj i zum za najviše 30 dokumenata u `$XDG_CONFIG_HOME/papirus/recent.tsv` (obično `~/.config/papirus/recent.tsv`). Za brisanje istorije zatvori Papirus i ukloni taj fajl. Rotacija važi samo tokom pregleda.

### Anotacije u 0.5.0

1. Izaberi tekst i pritisni **Ctrl+H** za žuti marker. Selekcija može da obuhvati više redova i strana. Svaka strana dobija zaseban marker.
2. Pritisni **Ctrl+M**, napiši belešku za trenutnu stranu i klikni na **Primeni**.
3. Otvori **Ctrl+J** ili **⋯ → Anotacije**. Iz liste možeš da odeš na stranu, izmeniš tekst beleške, dodaš komentar markeru ili obrišeš anotaciju.
4. Pritisni **Ctrl+S** i izaberi **novo ime**. Papirus otvara sačuvanu kopiju u istom tabu. Postojeći fajlovi, uključujući original, ostaju netaknuti.

Tačka ispred naslova označava nesnimljen nacrt. Nacrti ostaju u memoriji pri prelasku iz taba u tab. Sačuvaj ih pre štampe i izlaska. Obnova sesije pamti putanje, a nacrti se gube ako se proces prekine. Automatsko učitavanje je pauzirano dok dokument ima nesnimljene izmene.

Papirus upisuje standardne PDF anotacije tipa Highlight i Text. Potpisani i zaštićeni dokumenti otvaraju se samo za čitanje. Marker zahteva tekstualni sloj. Na sken možeš dodati belešku. Obrada velikih dokumenata može privremeno zahtevati više memorije jer se izmene primenjuju na kopiji.

### Novosti u 0.4.0

- **Rezultati pretrage** — pokreni pretragu sa Ctrl+F i Enter. Kartica „Nađi” prikazuje strane i broj pogodaka. Klik vodi na prvi pogodak na izabranoj strani. F3 i Shift+F3 prolaze kroz pojedinačne pogotke.
- **Redosled tabova** — prevuci naslov taba na drugi tab. Kada tabovi ne staju u prozor, pomeraj traku točkićem.
- **Prezentacija** — F5 prikazuje jednu stranu preko celog ekrana. Strelice, Page Up i Page Down menjaju stranu, Home i End vode na početak i kraj. Klik na levu trećinu vraća unazad, a na ostatak ide napred. Esc, F5 ili desni klik završavaju prezentaciju na izabranoj strani.
- **Veličina prozora** — pri zatvaranju se pamti veličina običnog prozora. Maksimizovan prozor i prikaz preko celog ekrana ne zamenjuju sačuvanu veličinu.

### Podešavanja i obeleživači

Meni ⋯ ili Ctrl+, otvara podešavanja. Obnova tabova i ponovno učitavanje izmenjenog PDF-a su opcioni. Pri pokretanju bez argumenata obnova vraća sačuvane tabove i aktivan dokument. Kada pokreneš Papirus sa putanjom, otvaraju se samo zadati dokumenti.

Ctrl+B dodaje ili uklanja obeleživač trenutne strane. F12 otvara bočni panel, a ★ prikazuje obeleživače za aktivni dokument. Papirus čuva podešavanja, obeleživače i opcionu sesiju u `settings.json` pored `recent.tsv`. Brisanje liste nedavnih fajlova ne briše ove podatke.

### Još opcija za čitanje

- **Strane i sadržaj** — otvori bočni panel preko ☰ ili F12. Klik na minijaturu vodi na stranu. Minijature prikazuju izvorni dokument i učitavaju se oko vidljivog dela liste.
- **Desni klik** na dokument otvara meni za kopiranje, izbor teksta, zum, štampu i noćno čitanje.
- **Noćno čitanje** invertuje boje PDF-a, uključujući fotografije. Tema interfejsa, sam fajl i štampa ostaju nepromenjeni.
- **Zatvoreni tabovi** — Ctrl+Shift+T vraća poslednji zatvoreni dokument. Istorija obuhvata do 30 različitih putanja u tekućoj sesiji.
- **Prevlačenje fajla** — na X11 prevuci lokalni PDF u prozor. Na nativnom Waylandu koristi Ctrl+O. Ako imaš XWayland, X11 režim možeš probati komandom `env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET papirus`.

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
| Ctrl+Shift+T | Vrati zatvoreni tab |
| Ctrl+H | Obeleži izabrani tekst markerom |
| Ctrl+M | Dodaj belešku na trenutnu stranu |
| Ctrl+J | Pregledaj i izmeni anotacije |
| Ctrl+S | Sačuvaj nacrt kao novi PDF |
| Ctrl+B | Dodaj ili ukloni obeleživač |
| Ctrl+, | Podešavanja |
| F1 | O Papirusu |
| Ctrl+I | Uključi ili isključi noćno čitanje |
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
| F5 | Pokreni ili završi prezentaciju |
| F11 | Ceo ekran |
| F12 | Sakrij / prikaži bočni panel |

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
| Pozadinska obrada PDF-a i slike strana | `src/document.rs`, `src/renderer.rs`, `src/thumbnails.rs` |
| Raspored, zum i kretanje | `src/layout.rs`, `src/navigation.rs` |
| Tekst i pretraga | `src/selection.rs`, `src/search.rs` |
| Tabovi, istorija dokumenata i štampa | `src/tabs.rs`, `src/session.rs`, `src/preferences.rs`, `src/printing.rs` |
| Anotacije i nacrti | `src/annotations.rs`, `src/editor.rs`, `ui/annotations.slint` |
| Prezentacija | `src/presentation.rs`, `ui/presentation.slint` |
| Interfejs | `ui/app.slint`, `ui/theme.slint`, `ui/tabs.slint`, `ui/results.slint`, `ui/thumbnails.slint` |

Pogledaj [plan razvoja](TODO.md) ili [prijavi problem](https://github.com/Kosava/Papirus/issues). Navedi distribuciju, verziju programa, korake za reprodukciju i očekivani rezultat. Primer PDF-a priloži samo ako ga smeš javno podeliti.

## Licenca

Izvorni kod Papirusa je pod [MIT licencom](LICENSE). PDFium i druge zavisnosti imaju sopstvene licence.

## Lokalni test paket za Arch i CachyOS

Pokreni `bash packaging/build-test.sh` za pripremu razvojnog paketa za x86_64. Ako već imaš paket u korenu projekta, pokreni `bash probaj.sh` za pregled testnog PDF-a bez instalacije ili `bash probaj.sh /putanja/do/dokumenta.pdf` za svoj dokument.

Za instalaciju razvojnog paketa koristi `sudo pacman -U ./papirus-0.5.0-1-x86_64.pkg.tar.zst`. Pri prvom pokretanju iz terminala pokretač koristi sistemski PDFium ako postoji u `/usr/lib`. U suprotnom preuzima izdanje 8044 sa GitHuba, proverava SHA-256 iz metapodataka izdanja i čuva biblioteku u korisničkom kešu. Za to su potrebni Python 3 i internet.

Za integracioni test sa stvarnim PDF-om pokreni iz korena projekta:

```sh
python3 packaging/pdfium.py "$PWD/target/pdfium"
LD_LIBRARY_PATH="$PWD/target/pdfium" cargo test --locked -- --ignored --skip measure_pdf
```

## Merenje performansi

Posle pripreme PDFium-a pokreni iz korena projekta:

```sh
LD_LIBRARY_PATH="$PWD/target/pdfium" python3 tools/bench.py
```

Skripta generiše dva PDF-a u privremenom direktorijumu i za svaki pokreće pet zasebnih procesa. Prva slika uključuje inicijalizaciju PDFium-a, otvaranje, dimenzije svih strana, sadržaj i renderovanje prve strane u širini od 1200 px. Pretraga obuhvata ceo dokument. Vršna memorija je Linux VmHWM testnog procesa. Merenje ne uključuje grafički prozor ni GPU.

Medijane na AMD Ryzen 5 8500G, CachyOS x86_64, PDFium 8044, Rust test profil bez optimizacije. Prva vrednost je početna implementacija 0.3.0 sa istim mernim kodom, druga je 0.4.0.

| Generisani dokument | Prva slika (ms) | Pretraga (ms) | Vršna memorija (KiB) |
|---|---:|---:|---:|
| 1.000 tekstualnih strana, 42.000 pogodaka | 64,96 → 38,89 | 164,58 → 165,58 | 55.024 → 48.232 |
| 100 strana sa istom rasterskom slikom bez teksta | 31,91 → 29,28 | 0,47 → 0,48 | 54.056 → 47.404 |

Sintetički uzorci dele resurse između strana. Knjige sa različitim skenovima mogu imati znatno drugačije rezultate.
