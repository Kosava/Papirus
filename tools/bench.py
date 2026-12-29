"""Generate deterministic PDFs and time Papirus's PDFium worker routines."""
import json
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import zlib


def stream(payload, params=b""):
    return (b"<< " + params + b" /Length " + str(len(payload)).encode()
            + b" >>\nstream\n" + payload + b"\nendstream")


def generate(path, count, raster):
    kids = " ".join(f"{i+5} 0 R" for i in range(count))
    objs = [b"<< /Type /Catalog /Pages 2 0 R >>",
            f"<< /Type /Pages /Count {count} /Kids [{kids}] >>".encode()]
    if raster:
        lines = [bytes([255])*1200 if y%34>10 else bytes([40])*1200 for y in range(1600)]
        objs += [stream(zlib.compress(b"".join(lines)), b"/Type /XObject /Subtype /Image /Width 1200 /Height 1600 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode"),
                 stream(b"q 600 0 0 800 0 0 cm /Im Do Q")]
        resource = "/XObject << /Im 3 0 R >>"
    else:
        objs += [b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
                 stream(b"BT /F1 12 Tf 20 780 Td 16 TL " + b"(Papirus reader benchmark) Tj T* " * 42 + b"ET")]
        resource = "/Font << /F1 3 0 R >>"
    objs += [f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Resources << {resource} >> /Contents 4 0 R >>".encode()] * count
    with path.open("wb") as f:
        f.write(b"%PDF-1.4\n")
        offsets = []
        for i, obj in enumerate(objs, 1):
            offsets.append(f.tell())
            f.write(f"{i} 0 obj\n".encode() + obj + b"\nendobj\n")
        pos = f.tell()
        size = len(objs)+1
        f.write(f"xref\n0 {size}\n0000000000 65535 f \n".encode())
        for offset in offsets:
            f.write(f"{offset:010} 00000 n \n".encode())
        f.write(f"trailer\n<< /Root 1 0 R /Size {size} >>\nstartxref\n{pos}\n%%EOF\n".encode())


if __name__ == "__main__":
    build = subprocess.check_output(["cargo", "test", "--locked", "--no-run", "--message-format=json-render-diagnostics"], text=True)
    exe = next(a["executable"] for a in map(json.loads,build.splitlines()) if a.get("executable") and a["target"]["name"]=="papirus")
    with tempfile.TemporaryDirectory() as tmp:
        for name, count, raster in [("text",1000,False), ("raster",100,True)]:
            path = Path(tmp)/f"{name}.pdf"
            generate(path,count,raster)
            runs = []
            for _ in range(5):
                log = subprocess.check_output([exe, "measure_pdf", "--ignored", "--nocapture"],env=dict(os.environ,PAPIRUS_BENCH=str(path)),text=True)
                runs.append([float(v) for v in log.split("METRICS ")[1].splitlines()[0].split()])
            print(name,count,"median (first_ms, search_ms, peak_KiB)",*[statistics.median(column) for column in zip(*runs)])
