use super::*;

// ──────────────────────────── radnik (PDFium nit) ────────────────────────────

fn bind_pdfium() -> Result<Box<dyn PdfiumLibraryBindings>, PdfiumError> {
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

    while let Ok(first) = rx.recv() {
        // Pokupi sve što se u međuvremenu nagomilalo, pa obradi redom.
        let mut batch = vec![first];
        batch.extend(rx.try_iter());

        // Od više zahteva za selekciju zanima nas samo poslednji.
        let last_select = batch.iter().rposition(|c| matches!(c, Cmd::Select { .. }));

        for (idx, cmd) in batch.into_iter().enumerate() {
            match cmd {
                Cmd::Open(path, pw) => match {
                    // Dokument drži pozajmicu lozinke, pa je „curimo“ (nekoliko bajtova po otvaranju zaštićenog fajla).
                    let pw_ref: Option<&'static str> =
                        pw.as_ref().map(|s| &*Box::leak(s.clone().into_boxed_str()));
                    pdfium.load_pdf_from_file(&path, pw_ref)
                } {
                    Ok(d) => {
                        cache.clear();
                        let sizes: Vec<(f32, f32)> = d
                            .pages()
                            .iter()
                            .map(|p| (p.width().value, p.height().value))
                            .collect();
                        let toc = collect_toc(&d);
                        let title = path
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        doc = Some(d);
                        post(move |app| app.on_opened(title, sizes, toc));
                    }
                    Err(PdfiumError::PdfiumLibraryInternalError(
                        PdfiumInternalError::PasswordError,
                    )) => {
                        let retry = pw.is_some();
                        post(move |app| app.need_password(path, retry));
                    }
                    Err(e) => {
                        let msg = format!("Ne mogu da otvorim „{}“: {e}", path.display());
                        post(move |app| app.show_error(msg));
                    }
                },

                Cmd::Render {
                    page,
                    px_w,
                    gen,
                    rot,
                } => {
                    let stale = gen != shared.gen.load(Relaxed)
                        || page < shared.lo.load(Relaxed)
                        || page > shared.hi.load(Relaxed);
                    if stale {
                        continue;
                    }
                    if let Some(d) = &doc {
                        if let Some(buf) = render_page(d, page, px_w, rot) {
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
                    let Some(d) = &doc else { continue };
                    let mut hits: Vec<Hit> = Vec::new();
                    let opts = PdfSearchOptions::new(); // nije osetljivo na velika/mala slova
                    for (i, page) in d.pages().iter().enumerate() {
                        if shared.search.load(Relaxed) != id {
                            break; // pokrenuta je novija pretraga
                        }
                        let Ok(text) = page.text() else { continue };
                        let Ok(search) = text.search(&query, &opts) else {
                            continue;
                        };
                        for segments in search.iter(PdfSearchDirection::SearchForward) {
                            let rects: Vec<[f32; 4]> = segments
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
                    if shared.search.load(Relaxed) == id {
                        post(move |app| app.on_search_done(id, hits));
                    }
                }
            }
        }
    }
}
