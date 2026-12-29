use super::*;
use annotations::{Edit, Entry};
use std::cell::Cell;

#[derive(Default)]
pub(super) struct Editor {
    drafts: RefCell<HashMap<PathBuf, Arc<[u8]>>>,
    busy: Cell<bool>,
}
impl Editor {
    pub(super) fn draft(&self, path: &Path) -> Option<Arc<[u8]>> {
        self.drafts.borrow().get(path).cloned()
    }
    pub(super) fn busy(&self) -> bool {
        self.busy.get()
    }
    pub(super) fn confirm_exit(&self) -> bool {
        !self.busy()
            && (self.drafts.borrow().is_empty()
                || confirm("Zatvori Papirus i odbaci sve nesačuvane izmene?"))
    }
    pub(super) fn confirm_close(&self, path: &Path) -> bool {
        if self.busy() {
            return false;
        }
        if self.draft(path).is_some() {
            if !confirm("Zatvori tab i odbaci nesačuvane izmene?") {
                return false;
            }
            self.drafts.borrow_mut().remove(path);
        }
        true
    }
}
fn confirm(question: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title("Papirus")
        .set_description(question)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}

impl App {
    fn editing(&self, value: bool) {
        self.editor.busy.set(value);
        if let Some(ui) = self.ui.upgrade() {
            ui.set_edit_busy(value);
        }
    }

    fn send_edit(&self, edit: Edit) {
        if self.editor.busy() {
            return;
        }
        self.editing(true);
        if self
            .tx
            .send(Cmd::Edit(edit, self.shared.doc.load(Relaxed)))
            .is_err()
        {
            self.editing(false);
            self.toast("PDF radnik nije dostupan");
        }
    }

    pub(super) fn highlight(&self) {
        let mut parts: Vec<_> = self
            .v
            .borrow()
            .sel_rects
            .iter()
            .filter(|(_, r)| !r.is_empty())
            .map(|(&n, r)| (n, r.clone()))
            .collect();
        if parts.is_empty() {
            self.toast("Prvo izaberi tekst za marker");
            return;
        }
        parts.sort_by_key(|p| p.0);
        self.send_edit(Edit::Highlight(parts));
    }

    pub(super) fn note_action(&self, action: &str, page: i32, index: i32, text: String) {
        let Some(ui) = self.ui.upgrade() else { return };
        if !ui.get_has_doc() || self.editor.busy() {
            return;
        }
        if action == "list" {
            self.editing(true);
            if self
                .tx
                .send(Cmd::ListNotes(self.shared.doc.load(Relaxed)))
                .is_err()
            {
                self.editing(false);
            }
            return;
        }
        if action == "save" {
            self.save_copy();
            return;
        }
        if page < 0 || page >= ui.get_page_count() {
            return;
        }
        let page = page as usize;
        match action {
            "jump" => {
                ui.set_dialog(0);
                self.jump_to(page, None);
            }
            "delete" if index >= 0 => {
                if confirm("Ukloni izabranu anotaciju?") {
                    self.send_edit(Edit::Change(page, index as usize, None));
                }
            }
            "write" => {
                let text = text.trim();
                if text.is_empty() || text.contains('\0') {
                    self.toast("Unesi tekst beleške");
                    return;
                }
                self.send_edit(if index < 0 {
                    Edit::Note(page, text.into())
                } else {
                    Edit::Change(page, index as usize, Some(text.into()))
                });
            }
            _ => {}
        }
    }

    pub(super) fn notes_ready(&self, result: Result<Vec<Entry>, String>) {
        self.editing(false);
        let Some(ui) = self.ui.upgrade() else { return };
        match result {
            Err(e) => self.toast(&e),
            Ok(entries) => {
                let rows = entries
                    .into_iter()
                    .map(|a| AnnotationItem {
                        page: a.page as i32,
                        index: a.index as i32,
                        highlight: a.highlight,
                        body: a.text.into(),
                    })
                    .collect::<Vec<_>>();
                ui.set_annotations(ModelRc::from(Rc::new(VecModel::from(rows))));
                ui.set_dialog(3);
            }
        }
    }

    pub(super) fn edit_ready(&self, result: Result<Arc<[u8]>, String>) {
        self.editing(false);
        let Some(ui) = self.ui.upgrade() else { return };
        let Some(path) = self.cur_path.borrow().clone() else {
            return;
        };
        match result {
            Err(e) => self.toast(&e),
            Ok(bytes) => {
                self.editor.drafts.borrow_mut().insert(path, bytes);
                ui.set_dirty(true);
                ui.set_dialog(0);
                self.sync_tabs();
                self.clear_selection();
                self.relayout(true);
                let doc = self.shared.doc.load(Relaxed);
                for page in self.thumb_range.borrow().clone() {
                    let _ = self.tx.send(Cmd::Thumbnail { page, doc });
                }
                self.toast("Izmena je u nacrtu. Ctrl+S čuva novu kopiju.");
            }
        }
    }

    pub(super) fn save_copy(&self) {
        if self.editor.busy() {
            return;
        }
        let Some(source) = self.cur_path.borrow().clone() else {
            return;
        };
        let Some(bytes) = self.editor.draft(&source) else {
            self.toast("Nema nesačuvanih izmena");
            return;
        };
        let name = source.file_stem().unwrap_or_default().to_string_lossy();
        let Some(mut dest) = rfd::FileDialog::new()
            .set_title("Sačuvaj kao novi PDF")
            .set_directory(source.parent().unwrap_or(Path::new(".")))
            .set_file_name(format!("{name} - beleške.pdf"))
            .add_filter("PDF", &["pdf"])
            .save_file()
        else {
            return;
        };
        if !dest
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        {
            dest.as_mut_os_string().push(".pdf");
        }
        if self.tabs.borrow().contains(&dest) {
            self.toast("Izaberi nov naziv PDF-a");
            return;
        }
        self.editing(true);
        std::thread::spawn(move || {
            let result = annotations::write_copy(&dest, &bytes);
            post(move |app| {
                app.editing(false);
                match result {
                    Ok(()) => {
                        let dest = std::fs::canonicalize(&dest).unwrap_or(dest);
                        app.editor.drafts.borrow_mut().remove(&source);
                        app.tabs.borrow_mut()[app.active.get()] = dest.clone();
                        *app.cur_path.borrow_mut() = Some(dest.clone());
                        *app.watch.borrow_mut() = preferences::Watch::new(&dest);
                        if let Some(ui) = app.ui.upgrade() {
                            ui.set_doc_title(
                                dest.file_stem()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .into_owned()
                                    .into(),
                            );
                            ui.set_dirty(false);
                            ui.set_dialog(0);
                        }
                        app.sync_tabs();
                        app.refresh_marks();
                        app.remember_current();
                        app.toast("Kopija je sačuvana i otvorena u ovom tabu");
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        app.toast("Fajl već postoji. Izaberi nov naziv.")
                    }
                    Err(e) => app.toast(&format!("Čuvanje nije uspelo: {e}")),
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drafts_are_separate_and_busy_editor_stops_exit() {
        let editor = Editor::default();
        editor.busy.set(true);
        assert!(!editor.confirm_exit());
        assert!(!editor.confirm_close(Path::new("a.pdf")));
        editor.busy.set(false);
        assert!(editor.confirm_exit());
        editor
            .drafts
            .borrow_mut()
            .insert("a.pdf".into(), Arc::from(&b"draft A"[..]));
        editor
            .drafts
            .borrow_mut()
            .insert("b.pdf".into(), Arc::from(&b"draft B"[..]));
        assert_eq!(
            editor.draft(Path::new("a.pdf")).unwrap().as_ref(),
            b"draft A"
        );
        assert_eq!(
            editor.draft(Path::new("b.pdf")).unwrap().as_ref(),
            b"draft B"
        );
        assert!(editor.draft(Path::new("c.pdf")).is_none());
    }
}
