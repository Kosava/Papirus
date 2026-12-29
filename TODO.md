# Plan razvoja Papirusa

Prvi cilj je pouzdano čitanje velikih dokumenata. Prioritet imaju greške koje prekidaju čitanje ili gube korisnikovu poziciju.

## Pre sledećeg izdanja

- [ ] Dodati integracione testove sa PDFium-om i malim test dokumentima za tekst, linkove, lozinke i oštećen PDF.
- [ ] Testirati brzo prebacivanje tabova tokom učitavanja. Rezultat starog zahteva ne sme da promeni naslov ili strane aktivnog taba.
- [ ] Proveriti čuvanje pozicije i zuma nakon zatvaranja i ponovnog otvaranja dokumenta.
- [ ] Proveriti alatnu traku na 640 px i pri skaliranju od 150% i 200%.
- [ ] Zaključati SHA-256 arhive PDFium-a u PKGBUILD-u i uključiti licence distribuiranih biblioteka.
- [ ] Izgraditi i instalirati paket u čistom Arch okruženju. Proveriti pokretanje iz menija, terminala i upravljača fajlovima.

## Performanse

- [ ] Izmeriti vreme do prve vidljive strane, vršnu memoriju i odziv tokom pretrage na tekstualnom PDF-u i skeniranoj knjizi. Zabeležiti hardver i verzije.
- [ ] Pretraživati u grupama strana tako da renderovanje vidljivih strana ima prednost. Prikazati prve rezultate pre kraja pretrage.
- [ ] Pri skrolovanju oslobađati slike iz prethodnog aktivnog opsega bez prolaska kroz sve strane.
- [ ] Ograničiti keš teksta i proveriti potrošnju memorije nakon selekcije celog dokumenta.

## Interfejs i čitanje

- [ ] Izdvojiti alatnu traku, tabove, bočni panel, dijaloge i temu u Slint komponente.
- [ ] Dodati minijature strana i korisničke obeleživače.
- [ ] Omogućiti prevlačenje PDF-a u prozor i kontekstni meni.
- [ ] Dodati vraćanje zatvorenog taba i opcionu obnovu sesije.
- [ ] Ponovo učitati izmenjeni PDF uz očuvanje položaja.
- [ ] Razdvojiti tamnu temu interfejsa od prikaza same PDF strane.

## Završeno

- [x] Uskladiti naziv programa, komandu i Arch paket.
- [x] Podeliti Rust kod po odgovornostima.
- [x] Ispraviti preskakanje leve strane pri skoku u dvostranom prikazu i režimu knjige.
- [x] Dodati regresione i jedinične testove i definisati automatsku proveru za GitHub.
