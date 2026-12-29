# Plan razvoja Papirusa

Prvi cilj je pouzdano čitanje velikih dokumenata. Prioritet imaju greške koje prekidaju čitanje ili gube korisnikovu poziciju.

## Pre sledećeg izdanja

- [x] Dodati PDFium test za čitanje, pretragu, linkove, rotaciju i neispravan ulaz.
- [ ] Proveriti PDFium test na čistom sistemu i dodati PDF sa lozinkom.
- [ ] Testirati brzo prebacivanje tabova tokom učitavanja. Rezultat starog zahteva ne sme da promeni naslov ili strane aktivnog taba.
- [ ] Proveriti čuvanje pozicije i zuma nakon zatvaranja i ponovnog otvaranja dokumenta.
- [ ] Proveriti alatnu traku na 640 px i pri skaliranju od 150% i 200%.
- [ ] Zaključati SHA-256 arhive PDFium-a u PKGBUILD-u i uključiti licence distribuiranih biblioteka.
- [ ] Izgraditi i instalirati paket u čistom Arch okruženju. Proveriti pokretanje iz menija, terminala i upravljača fajlovima.

## Performanse

- [x] Dodati ponovljivo merenje do prve renderovane slike, pretrage i memorije na generisanim PDF-ovima.

- [ ] Izmeriti vreme do prve vidljive strane, vršnu memoriju i odziv tokom pretrage na tekstualnom PDF-u i skeniranoj knjizi. Zabeležiti hardver i verzije.
- [x] Pretraživati u grupama strana tako da renderovanje vidljivih strana ima prednost. Prikazati prve rezultate pre kraja pretrage.
- [x] Pri skrolovanju oslobađati slike iz prethodnog aktivnog opsega bez prolaska kroz sve strane.
- [ ] Ograničiti keš teksta i proveriti potrošnju memorije nakon selekcije celog dokumenta.

## Interfejs i čitanje

- [x] Izdvojiti tabove, temu, rezultate i prezentaciju u Slint komponente.
- [ ] Izdvojiti alatnu traku, ostatak bočnog panela i dijaloge.
- [x] Dodati grupisane rezultate, premeštanje tabova, pamćenje dimenzija prozora i režim prezentacije.
- [x] Dodati minijature strana.
- [x] Dodati korisničke obeleživače.
- [x] Dodati kontekstni meni i podršku za prevlačenje PDF-a na X11.
- [ ] Proveriti prevlačenje na XWaylandu i dodati podršku za nativni Wayland.
- [x] Dodati vraćanje zatvorenog taba.
- [x] Dodati opcionu obnovu sesije.
- [x] Ponovo učitati izmenjeni PDF uz očuvanje položaja.
- [x] Razdvojiti tamnu temu interfejsa od prikaza same PDF strane.

## Anotacije

- [x] Obeležiti tekst preko više redova i strana i dodati Unicode beleške.
- [x] Pregledati, menjati i brisati tekstualne beleške i komentare na markerima.
- [x] Čuvati nacrte zasebno po tabu i izvesti novi PDF bez prepisivanja postojećih fajlova.
- [x] Proveriti upis, ponovno otvaranje i očuvanje linkova u PDFium-u i Poppler-u.
- [ ] Izmeriti potrošnju memorije pri izmeni velike skenirane knjige.
- [ ] Dodati poništavanje i vraćanje izmena i izbor boje markera.

## Završeno

- [x] Dodati podešavanja, ikonicu i dijalog sa verzijom i vezom do projekta.
- [x] Prilagoditi alatnu traku širini prozora i proveriti prikaz dijaloga na 640 × 360.

- [x] Uskladiti naziv programa, komandu i Arch paket.
- [x] Podeliti Rust kod po odgovornostima.
- [x] Ispraviti preskakanje leve strane pri skoku u dvostranom prikazu i režimu knjige.
- [x] Dodati regresione i jedinične testove i definisati automatsku proveru za GitHub.
