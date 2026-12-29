use super::*;

// ──────────────────────────── radnik (PDFium nit) ────────────────────────────

pub(super) fn bind_pdfium() -> Result<Box<dyn PdfiumLibraryBindings>, PdfiumError> {
    // 1) pored izvršnog fajla, 2) sistemska biblioteka (npr. /usr/lib/libpdfium.so)
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
    {
        if let Ok(b) = Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(&dir)) {
            return Ok(b);
        }
    }
    Pdfium::bind_to_system_library()
}

// PDFium može da pročita dimenzije bez otvaranja sadržaja svake strane.
fn page_dimensions(doc: &PdfDocument) -> Result<Vec<(f32, f32)>, PdfiumError> {
    let pages = doc.pages();
    (0..pages.len())
        .map(|i| match pages.page_size(i) {
            Ok(r) if r.width().value > 0. && r.height().value > 0. => {
                Ok((r.width().value, r.height().value))
            }
            _ => pages.get(i).map(|p| (p.width().value, p.height().value)),
        })
        .collect()
}

fn collect_toc(doc: &PdfDocument) -> Vec<TocEntry> {
    let mut out = Vec::new();
    for b in doc.bookmarks().iter() {
        let title = b.title().unwrap_or_default();
        if title.trim().is_empty() {
            continue;
        }
        let Some(page) = b.destination().and_then(|d| d.page_index().ok()) else {
            continue;
        };
        let mut depth = 0;
        let mut cur = b.parent();
        while let Some(p) = cur {
            depth += 1;
            cur = p.parent();
        }
        out.push(TocEntry {
            title,
            page: page as usize,
            depth,
        });
    }
    out
}

/// Odredište linka: strana (+ y u tačkama ako ga PDF navodi).
fn dest_target(d: &PdfDestination) -> Option<LinkTarget> {
    let page = d.page_index().ok()? as usize;
    let y = match d.view_settings() {
        Ok(PdfDestinationViewSettings::SpecificCoordinatesAndZoom(_, Some(y), _)) => Some(y.value),
        Ok(PdfDestinationViewSettings::FitPageHorizontallyToWindow(Some(y))) => Some(y.value),
        _ => None,
    };
    Some(LinkTarget::Page { page, y })
}

fn collect_links(doc: &PdfDocument, page: usize) -> Vec<LinkInfo> {
    let Ok(p) = doc.pages().get(page as PdfPageIndex) else {
        return vec![];
    };
    let mut out = Vec::new();
    for link in p.links().iter() {
        let Ok(r) = link.rect() else { continue };
        let rect = [
            r.left().value,
            r.bottom().value,
            r.right().value,
            r.top().value,
        ];
        let target = match link.action() {
            Some(PdfAction::Uri(u)) => u.uri().ok().map(LinkTarget::Uri),
            Some(PdfAction::LocalDestination(l)) => {
                l.destination().ok().and_then(|d| dest_target(&d))
            }
            Some(_) => None,
            None => link.destination().and_then(|d| dest_target(&d)),
        };
        if let Some(target) = target {
            out.push(LinkInfo { rect, target });
        }
    }
    out
}

/// Položaj kursora za jednu tačku selekcije: (strana, indeks znaka).
fn resolve_caret(
    doc: &PdfDocument,
    cache: &mut TextCache,
    pt: SelPt,
    n_pages: usize,
) -> (usize, usize) {
    match pt {
        SelPt::DocStart => (0, 0),
        SelPt::DocEnd => {
            let last = n_pages.saturating_sub(1);
            (last, cache.get(doc, last).len())
        }
        SelPt::Point { page, x, y } => {
            let page = page.min(n_pages.saturating_sub(1));
            (page, caret_at(cache.get(doc, page), x, y))
        }
    }
}

pub(super) fn worker(rx: Receiver<Cmd>, shared: Arc<Shared>) {
    let bindings = match bind_pdfium() {
        Ok(b) => b,
        Err(e) => {
            let msg = format!("PDFium biblioteka nije pronađena (libpdfium.so): {e}");
            post(move |app| app.show_error(msg));
            return;
        }
    };
    let pdfium = Pdfium::new(bindings);
    let mut doc: Option<PdfDocument> = None;
    let mut cache = TextCache::default();

    let mut pending: Option<SearchJob> = None;
    loop {
        // Dok pretraga traje, proveri red pre svake grupe strana.
        let first = if pending.is_some() {
            match rx.try_recv() {
                Ok(cmd) => cmd,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    let mut job = pending.take().unwrap();
                    let Some(d) = doc.as_ref() else { continue };
                    if let Some((hits, done)) = job.advance(d, &shared.search) {
                        let id = job.id;
                        if done || !hits.is_empty() {
                            post(move |app| app.on_search_batch(id, hits, done));
                        }
                        if !done {
                            pending = Some(job);
                        }
                    }
                    continue;
                }
            }
        } else {
            let Ok(cmd) = rx.recv() else { break };
            cmd
        };
        let mut batch = vec![first];
        batch.extend(rx.try_iter());

        // Od više zahteva za selekciju zanima nas samo poslednji.
        let last_select = batch.iter().rposition(|c| matches!(c, Cmd::Select { .. }));

        for (idx, cmd) in batch.into_iter().enumerate() {
            match cmd {
                Cmd::ListNotes(serial) => {
                    if serial != shared.doc.load(Relaxed) {
                        continue;
                    }
                    let result = doc
                        .as_ref()
                        .ok_or_else(|| "Nema dokumenta".to_string())
                        .and_then(|d| annotations::list(d).map_err(|e| e.to_string()));
                    post(move |app| app.notes_ready(result));
                }
                Cmd::Edit(edit, serial) => {
                    if serial != shared.doc.load(Relaxed) {
                        continue;
                    }
                    let result = doc
                        .as_ref()
                        .ok_or_else(|| "Nema dokumenta".to_string())
                        .and_then(|d| annotations::edited(&pdfium, d, edit))
                        .and_then(|bytes| {
                            let updated = pdfium
                                .load_pdf_from_reader(std::io::Cursor::new(bytes.clone()), None)
                                .map_err(|e| e.to_string())?;
                            doc = Some(updated);
                            cache.clear();
                            Ok(bytes)
                        });
                    post(move |app| app.edit_ready(result));
                }
                Cmd::Open(path, pw, serial, draft) => match {
                    if serial != shared.doc.load(Relaxed) {
                        continue;
                    }
                    pending = None;
                    // Dokument drži pozajmicu lozinke, pa je „curimo“ (nekoliko bajtova po otvaranju zaštićenog fajla).
                    let pw_ref: Option<&'static str> =
                        pw.as_ref().map(|s| &*Box::leak(s.clone().into_boxed_str()));
                    match draft {
                        Some(bytes) => {
                            pdfium.load_pdf_from_reader(std::io::Cursor::new(bytes), None)
                        }
                        None => pdfium.load_pdf_from_file(&path, pw_ref),
                    }
                } {
                    Ok(d) => {
                        cache.clear();
                        let sizes = match page_dimensions(&d) {
                            Ok(sizes) => sizes,
                            Err(e) => {
                                let msg = format!("Ne mogu da pročitam dimenzije strana: {e}");
                                post(move |app| {
                                    if serial == app.shared.doc.load(Relaxed) {
                                        app.show_error(msg)
                                    }
                                });
                                continue;
                            }
                        };
                        let toc = collect_toc(&d);
                        let title = path
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        doc = Some(d);
                        post(move |app| {
                            if serial == app.shared.doc.load(Relaxed) {
                                app.on_opened(title, sizes, toc)
                            }
                        });
                    }
                    Err(PdfiumError::PdfiumLibraryInternalError(
                        PdfiumInternalError::PasswordError,
                    )) => {
                        let retry = pw.is_some();
                        post(move |app| {
                            if serial == app.shared.doc.load(Relaxed) {
                                app.need_password(path, retry)
                            }
                        });
                    }
                    Err(e) => {
                        let msg = format!("Ne mogu da otvorim „{}“: {e}", path.display());
                        post(move |app| {
                            if serial == app.shared.doc.load(Relaxed) {
                                app.show_error(msg)
                            }
                        });
                    }
                },

                Cmd::Slide {
                    page,
                    width,
                    rot,
                    id,
                    inverted,
                } => {
                    if id != shared.slide.load(Relaxed) {
                        continue;
                    }
                    let mut image = doc.as_ref().and_then(|d| render_page(d, page, width, rot));
                    if inverted {
                        if let Some(buf) = &mut image {
                            renderer::invert_rgb(buf.make_mut_bytes());
                        }
                    }
                    post(move |app| app.slide_ready(id, image));
                }
                Cmd::Thumbnail { page, doc: serial } => {
                    if serial != shared.doc.load(Relaxed)
                        || page < shared.thumb_lo.load(Relaxed)
                        || page >= shared.thumb_end.load(Relaxed)
                    {
                        continue;
                    }
                    if let Some(d) = &doc {
                        let Ok(p) = d.pages().get(page as PdfPageIndex) else {
                            continue;
                        };
                        let width = (240. * p.width().value / p.height().value.max(1.))
                            .clamp(1., 192.) as u32;
                        drop(p);
                        if let Some(buf) = render_page(d, page, width, 0) {
                            post(move |app| app.on_thumbnail(serial, page, buf));
                        }
                    }
                }
                Cmd::Render {
                    page,
                    px_w,
                    gen,
                    rot,
                    inverted,
                } => {
                    let stale = gen != shared.gen.load(Relaxed)
                        || page < shared.lo.load(Relaxed)
                        || page > shared.hi.load(Relaxed);
                    if stale {
                        continue;
                    }
                    if let Some(d) = &doc {
                        if let Some(mut buf) = render_page(d, page, px_w, rot) {
                            if inverted {
                                renderer::invert_rgb(buf.make_mut_bytes());
                            }
                            post(move |app| app.on_rendered(page, px_w, gen, buf));
                        }
                    }
                }

                Cmd::Links { page, doc: ds } => {
                    if ds != shared.doc.load(Relaxed) {
                        continue;
                    }
                    if let Some(d) = &doc {
                        let links = collect_links(d, page);
                        post(move |app| app.on_links(ds, page, links));
                    }
                }

                Cmd::Select { a, b, id, doc: ds } => {
                    if Some(idx) != last_select
                        || id != shared.sel.load(Relaxed)
                        || ds != shared.doc.load(Relaxed)
                    {
                        continue;
                    }
                    let Some(d) = &doc else { continue };
                    let n = d.pages().len() as usize;
                    let ca = resolve_caret(d, &mut cache, a, n);
                    let cb = resolve_caret(d, &mut cache, b, n);
                    let (s, e) = if ca <= cb { (ca, cb) } else { (cb, ca) };

                    let mut rects: Vec<(usize, Vec<[f32; 4]>)> = Vec::new();
                    let mut text = String::new();
                    if s != e {
                        for p in s.0..=e.0 {
                            let chars = cache.get(d, p);
                            let lo = if p == s.0 { s.1.min(chars.len()) } else { 0 };
                            let hi = if p == e.0 {
                                e.1.min(chars.len())
                            } else {
                                chars.len()
                            };
                            if lo >= hi {
                                continue;
                            }
                            let slice = &chars[lo..hi];
                            if !text.is_empty() {
                                text.push('\n');
                            }
                            append_text(&mut text, slice);
                            rects.push((p, line_rects(slice)));
                        }
                    }
                    post(move |app| app.on_selected(id, ds, rects, text));
                }

                Cmd::SelectWord {
                    page,
                    x,
                    y,
                    id,
                    doc: ds,
                } => {
                    if id != shared.sel.load(Relaxed) || ds != shared.doc.load(Relaxed) {
                        continue;
                    }
                    let Some(d) = &doc else { continue };
                    let chars = cache.get(d, page);
                    let mut rects = Vec::new();
                    let mut text = String::new();
                    if let Some((lo, hi)) = word_at(chars, x, y) {
                        append_text(&mut text, &chars[lo..hi]);
                        rects.push((page, line_rects(&chars[lo..hi])));
                    }
                    post(move |app| app.on_selected(id, ds, rects, text));
                }

                Cmd::Search { query, id } => {
                    pending = Some(SearchJob { query, id, next: 0 });
                }
            }
        }
    }
}

struct SearchJob {
    query: String,
    id: u64,
    next: usize,
}

impl SearchJob {
    // None znači da je korisnik zatvorio dokument ili promenio upit.
    fn advance(&mut self, doc: &PdfDocument, current: &AtomicU64) -> Option<(Vec<Hit>, bool)> {
        let mut hits = Vec::new();
        let opts = PdfSearchOptions::new();
        let count = doc.pages().len() as usize;
        let start = std::time::Instant::now();
        let end = (self.next + 8).min(count);
        while self.next < end {
            if current.load(Relaxed) != self.id {
                return None;
            }
            let i = self.next;
            self.next += 1;
            if let Ok(page) = doc.pages().get(i as PdfPageIndex) {
                if let Ok(text) = page.text() {
                    if let Ok(search) = text.search(&self.query, &opts) {
                        for segments in search.iter(PdfSearchDirection::SearchForward) {
                            if current.load(Relaxed) != self.id {
                                return None;
                            }
                            let rects: Vec<_> = segments
                                .iter()
                                .map(|s| {
                                    let b = s.bounds();
                                    [
                                        b.left().value,
                                        b.bottom().value,
                                        b.right().value,
                                        b.top().value,
                                    ]
                                })
                                .collect();
                            if !rects.is_empty() {
                                hits.push(Hit { page: i, rects });
                            }
                        }
                    }
                }
            }
            if !hits.is_empty() || start.elapsed() >= Duration::from_millis(8) {
                break;
            }
        }
        Some((hits, self.next == count))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires libpdfium.so"]
    fn pdfium_reading_pipeline() {
        let engine = Pdfium::new(bind_pdfium().expect("libpdfium.so"));
        assert!(engine
            .load_pdf_from_byte_slice(b"broken document", None)
            .is_err());
        let doc = engine
            .load_pdf_from_byte_slice(include_bytes!("../tests/fixtures/reading.pdf"), None)
            .unwrap();
        assert_eq!(doc.pages().len(), 2);
        assert_eq!(page_dimensions(&doc).unwrap(), [(400., 200.), (200., 400.)]);
        let page = doc.pages().get(0).unwrap();
        let text = page.text().unwrap();
        assert_eq!(text.all().trim(), "Papirus PDF test");
        let opts = PdfSearchOptions::new();
        let search = text.search("Papirus", &opts).unwrap();
        assert_eq!(search.iter(PdfSearchDirection::SearchForward).count(), 1);
        let current = AtomicU64::new(42);
        let mut job = SearchJob {
            query: "Papirus".into(),
            id: 42,
            next: 0,
        };
        let (first, done) = job.advance(&doc, &current).unwrap();
        assert!(!done);
        assert_eq!(first[0].page, 0);
        let (second, done) = job.advance(&doc, &current).unwrap();
        assert!(done);
        assert_eq!(second[0].page, 1);
        job.next = 0;
        current.store(43, Relaxed);
        assert!(job.advance(&doc, &current).is_none());
        let links = collect_links(&doc, 0);
        assert_eq!(links.len(), 1);
        assert_eq!(
            links[0].target,
            LinkTarget::Uri("https://github.com/Kosava/Papirus".into())
        );
        assert!(collect_links(&doc, 1).is_empty());
        for (index, rotation, height) in [(0, 0, 100), (0, 1, 400), (1, 0, 400)] {
            let image = render_page(&doc, index, 200, rotation).unwrap();
            assert_eq!((image.width(), image.height()), (200, height));
            assert!(image
                .as_bytes()
                .chunks_exact(4)
                .any(|px| px[0] < 128 && px[3] > 0));
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "manual PDFium benchmark via tools/bench.py"]
fn measure_pdf() {
    let path =
        std::env::var_os("PAPIRUS_BENCH").unwrap_or_else(|| "tests/fixtures/reading.pdf".into());
    let start = std::time::Instant::now();
    let engine = Pdfium::new(bind_pdfium().unwrap());
    let d = engine.load_pdf_from_file(&path, None).unwrap();
    let sizes = page_dimensions(&d).unwrap();
    std::hint::black_box((sizes, collect_toc(&d)));
    let image = render_page(&d, 0, 1200, 0).unwrap();
    let first = start.elapsed();
    let search = std::time::Instant::now();
    let current = AtomicU64::new(1);
    let mut job = SearchJob {
        query: "Papirus".into(),
        id: 1,
        next: 0,
    };
    let mut results = Vec::new();
    loop {
        let (hits, done) = job.advance(&d, &current).unwrap();
        results.extend(hits);
        if done {
            break;
        }
    }
    let elapsed = search.elapsed();
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let peak = status
        .lines()
        .find(|l| l.starts_with("VmHWM:"))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap();
    println!(
        "METRICS {:.2} {:.2} {}",
        first.as_secs_f64() * 1000.,
        elapsed.as_secs_f64() * 1000.,
        peak
    );
    std::hint::black_box((image, results));
}
