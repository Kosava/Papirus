# Maintainer: Kosava <10569739+Kosava@users.noreply.github.com>

pkgname=papirus
pkgver=0.3.0
pkgrel=1
pkgdesc="Brzi i lagani PDF pregledač napravljen sa Rust-om i Slint UI"
arch=('x86_64')
url="https://github.com/Kosava/Papirus"
license=('MIT')
depends=('gcc-libs' 'glibc' 'fontconfig' 'libxkbcommon' 'mesa')
optdepends=('xdg-utils: otvaranje spoljašnjih linkova iz PDF-a' 'cups: štampa (Ctrl+P)')
makedepends=('cargo' 'rust')
install="${pkgname}.install"

source=(
    "pdfium-linux-x64.tgz::https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/8044/pdfium-linux-x64.tgz"
)
sha256sums=('SKIP')

prepare() {
    cd "$srcdir"
    mkdir -p project/src project/ui
    cd project
    cp "$startdir/Cargo.toml" .
    cp "$startdir/Cargo.lock" .
    cp "$startdir/build.rs" .
    cp "$startdir/LICENSE" .
    cp "$startdir/src/"*.rs src/
    cp "$startdir/ui/"*.slint ui/
    cp "$startdir/ui/papirus.svg" ui/
    mkdir -p tests/fixtures
    cp "$startdir/tests/fixtures/reading.pdf" tests/fixtures/

    export RUSTUP_TOOLCHAIN=stable
    cargo fetch --locked --target "$(rustc -vV | sed -n 's/host: //p')"
}

build() {
    cd "$srcdir/project"
    export RUSTUP_TOOLCHAIN=stable
    export CARGO_TARGET_DIR=target
    cargo build --frozen --release
}

package() {
    cd "$srcdir"

    install -Dm755 "project/target/release/${pkgname}" "$pkgdir/usr/bin/${pkgname}"

    # PDFium biblioteka
    install -Dm755 "lib/libpdfium.so" "$pkgdir/usr/lib/libpdfium.so"

    install -Dm644 "$startdir/${pkgname}.desktop" "$pkgdir/usr/share/applications/${pkgname}.desktop"
    install -Dm644 "$startdir/ui/papirus.svg" "$pkgdir/usr/share/icons/hicolor/scalable/apps/papirus.svg"

    install -Dm644 "project/LICENSE" "$pkgdir/usr/share/licenses/${pkgname}/LICENSE"
}
