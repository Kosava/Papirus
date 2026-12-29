"""Fetch the pinned Linux x86-64 PDFium runtime into a private directory."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import tarfile
import tempfile
from urllib.request import urlopen

VERSION = "8044"
ASSET = "pdfium-linux-x64.tgz"


def fetch(dest):
    dest.mkdir(mode=0o700, parents=True, exist_ok=True)
    target = dest / "libpdfium.so"
    if target.is_file():
        return
    print("Papirus — preuzimam PDFium sa GitHuba…", file=sys.stderr)
    api = "https://api.github.com/repos/bblanchon/pdfium-binaries/releases/tags/"
    with urlopen(api + "chromium%2F" + VERSION, timeout=30) as response:
        release = json.load(response)
    asset = next(a for a in release["assets"] if a["name"] == ASSET)
    with tempfile.TemporaryDirectory(dir=dest) as scratch:
        archive = Path(scratch) / ASSET
        with urlopen(asset["browser_download_url"], timeout=90) as response, archive.open("wb") as out:
            shutil.copyfileobj(response, out)
        checksum = hashlib.sha256(archive.read_bytes()).hexdigest()
        if asset.get("digest") != "sha256:" + checksum:
            raise ValueError("GitHub SHA-256 nije dostupan ili se ne poklapa")
        library = Path(scratch) / target.name
        with tarfile.open(archive) as tar:
            member = next(m for m in tar if m.isfile() and Path(m.name) == Path("lib/libpdfium.so"))
            with tar.extractfile(member) as source, library.open("wb") as out:
                shutil.copyfileobj(source, out)
        os.replace(library, target)


if __name__ == "__main__":
    try:
        fetch(Path(sys.argv[1]))
    except Exception as exc:
        sys.exit(f"PDFium nije preuzet ({exc}). Proveri vezu i pokreni ponovo.")
