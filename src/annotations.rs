use super::*;
use std::io::Write;

pub(super) enum Edit {
    Highlight(Vec<(usize, Vec<[f32; 4]>)>),
    Note(usize, String),
    Change(usize, usize, Option<String>),
}

pub(super) struct Entry {
    pub page: usize,
    pub index: usize,
    pub highlight: bool,
    pub text: String,
}

pub(super) fn list(doc: &PdfDocument) -> Result<Vec<Entry>, PdfiumError> {
    let mut entries = vec![];
    for n in 0..doc.pages().len() {
        let page = doc.pages().get(n)?;
        for i in page.annotations().as_range() {
            let a = page.annotations().get(i)?;
            let highlight = match a.annotation_type() {
                PdfPageAnnotationType::Text => false,
                PdfPageAnnotationType::Highlight => true,
                _ => continue,
            };
            entries.push(Entry {
                page: n as usize,
                index: i,
                highlight,
                text: a.contents().unwrap_or_default(),
            });
        }
    }
    Ok(entries)
}

fn editable_page<'a>(doc: &'a PdfDocument, index: usize) -> Result<PdfPage<'a>, PdfiumError> {
    let mut page = doc.pages().get(index as PdfPageIndex)?;
    // Anotacije pripadaju rečniku strane, a tok sadržaja ostaje netaknut.
    page.set_content_regeneration_strategy(PdfPageContentRegenerationStrategy::Manual);
    Ok(page)
}

fn apply(doc: &PdfDocument, edit: Edit) -> Result<(), PdfiumError> {
    match edit {
        Edit::Highlight(parts) => {
            for (n, lines) in parts {
                let Some(mut bounds) = lines.first().copied() else {
                    continue;
                };
                for r in &lines {
                    bounds[0] = bounds[0].min(r[0]);
                    bounds[1] = bounds[1].min(r[1]);
                    bounds[2] = bounds[2].max(r[2]);
                    bounds[3] = bounds[3].max(r[3]);
                }
                let mut page = editable_page(doc, n)?;
                let mut mark = page.annotations_mut().create_highlight_annotation()?;
                let [l, b, r, t] = bounds;
                mark.set_bounds(PdfRect::new_from_values(b, l, t, r))?;
                mark.set_stroke_color(PdfColor::new(255, 220, 38, 130))?;
                for [l, b, r, t] in lines {
                    mark.attachment_points_mut()
                        .create_attachment_point_at_end(PdfQuadPoints::new_from_values(
                            l, t, r, t, l, b, r, b,
                        ))?;
                }
            }
        }
        Edit::Note(n, text) => {
            let mut page = editable_page(doc, n)?;
            let count = page
                .annotations()
                .iter()
                .filter(|a| a.annotation_type() == PdfPageAnnotationType::Text)
                .count();
            let x = (page.width().value - 30.).max(0.);
            let y =
                (page.height().value - 30. - (count as f32 * 24.) % page.height().value.max(1.))
                    .max(0.);
            let mut note = page.annotations_mut().create_text_annotation(&text)?;
            note.set_bounds(PdfRect::new_from_values(y, x, y + 20., x + 20.))?;
        }
        Edit::Change(n, index, text) => {
            let mut page = editable_page(doc, n)?;
            let mut annotation = page.annotations().get(index)?;
            if !matches!(
                annotation.annotation_type(),
                PdfPageAnnotationType::Text | PdfPageAnnotationType::Highlight
            ) {
                return Err(PdfiumError::PageAnnotationIndexOutOfBounds);
            }
            if let Some(text) = text {
                annotation.set_contents(&text)?;
            } else {
                page.annotations_mut().delete_annotation(annotation)?;
            }
        }
    }
    Ok(())
}

pub(super) fn edited(
    engine: &Pdfium,
    source: &PdfDocument,
    edit: Edit,
) -> Result<Arc<[u8]>, String> {
    if !matches!(
        source.permissions().security_handler_revision(),
        Ok(PdfSecurityHandlerRevision::Unprotected)
    ) || !source.signatures().is_empty()
    {
        return Err("Zaštićen ili potpisan PDF je samo za čitanje.".into());
    }
    let err = |e: PdfiumError| format!("Greška pri izmeni PDF-a: {e}");
    let doc = engine
        .load_pdf_from_byte_vec(source.save_to_bytes().map_err(err)?, None)
        .map_err(err)?;
    apply(&doc, edit).map_err(err)?;
    let bytes = doc.save_to_bytes().map_err(err)?;
    drop(doc);
    let check = engine.load_pdf_from_byte_slice(&bytes, None).map_err(err)?;
    if check.pages().len() != source.pages().len() {
        return Err("Neispravan broj strana u kopiji".into());
    }
    drop(check);
    Ok(bytes.into())
}

pub(super) fn write_copy(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_file_survives_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("knjiga.pdf");
        write_copy(&path, b"original").unwrap();
        assert!(write_copy(&path, b"overwrite").is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"original");
    }
    #[test]
    #[ignore = "requires libpdfium.so"]
    fn annotation_roundtrip() {
        let engine = Pdfium::new(document::bind_pdfium().unwrap());
        let original = engine
            .load_pdf_from_byte_slice(include_bytes!("../tests/fixtures/reading.pdf"), None)
            .unwrap();
        let bytes = edited(
            &engine,
            &original,
            Edit::Highlight(vec![
                (0, vec![[40., 145., 172., 166.], [40., 120., 140., 138.]]),
                (1, vec![[40., 145., 172., 166.]]),
            ]),
        )
        .unwrap();
        let marked = engine.load_pdf_from_byte_slice(&bytes, None).unwrap();
        let bytes = edited(&engine, &marked, Edit::Note(0, "Čitanje • Ћирилица".into())).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let copy = temp.path().join("beleške.pdf");
        write_copy(&copy, &bytes).unwrap();
        let notes = engine.load_pdf_from_file(&copy, None).unwrap();
        let entries = list(&notes).unwrap();
        assert_eq!(entries.len(), 3);
        let draft: Arc<[u8]> = bytes.into();
        let reopened = engine
            .load_pdf_from_reader(std::io::Cursor::new(draft), None)
            .unwrap();
        assert_eq!(list(&reopened).unwrap()[1].text, "Čitanje • Ћирилица");
        assert!(apply(&reopened, Edit::Change(0, 0, None)).is_err());
        assert_eq!(reopened.pages().get(0).unwrap().links().iter().count(), 1);
        assert!(entries[0].highlight);
        assert_eq!(entries[1].text, "Čitanje • Ћирилица");
        assert_eq!(entries[2].page, 1);
        assert!(list(&original).unwrap().is_empty());
        let page = notes.pages().get(0).unwrap();
        let a = page.annotations().get(entries[0].index).unwrap();
        assert_eq!(
            a.as_highlight_annotation()
                .unwrap()
                .attachment_points()
                .len(),
            2
        );
        let image = render_page(&notes, 0, 400, 0).unwrap();
        let pixel = image.as_slice()[72 * 400 + 80];
        assert!(pixel.b < pixel.r, "marker missing: {pixel:?}");
        let bytes = edited(
            &engine,
            &notes,
            Edit::Change(0, entries[1].index, Some("Nova".into())),
        )
        .unwrap();
        let changed = engine.load_pdf_from_byte_slice(&bytes, None).unwrap();
        assert_eq!(list(&changed).unwrap()[1].text, "Nova");
        let bytes = edited(&engine, &changed, Edit::Change(0, entries[0].index, None)).unwrap();
        let deleted = engine.load_pdf_from_byte_slice(&bytes, None).unwrap();
        assert_eq!(list(&deleted).unwrap().len(), 2);
        assert_eq!(
            deleted.pages().get(0).unwrap().text().unwrap().all().trim(),
            "Papirus PDF test"
        );
    }
}
