use super::*;

impl App {
    // ---------- tabovi ----------

    pub(super) fn sync_tabs(&self) {
        let active = self.active.get();
        let items: Vec<TabItem> = self
            .tabs
            .borrow()
            .iter()
            .enumerate()
            .map(|(i, p)| TabItem {
                title: format!(
                    "{}{}",
                    if self.editor.draft(p).is_some() {
                        "• "
                    } else {
                        ""
                    },
                    p.file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default()
                )
                .into(),
                active: i == active,
            })
            .collect();
        self.tab_model.set_vec(items);
        if let Some(ui) = self.ui.upgrade() {
            ui.set_active_tab(active as i32);
        }
    }

    /// Otvori fajl u novom tabu (ili pređi na tab ako je već otvoren).
    pub(super) fn open_tab(&self, path: PathBuf) {
        if self.editor.busy() {
            return;
        }
        let path = std::fs::canonicalize(&path).unwrap_or(path);
        self.closed.borrow_mut().retain(|p| p != &path);
        let existing = self.tabs.borrow().iter().position(|p| *p == path);
        match existing {
            Some(i) => self.switch_to(i),
            None => {
                self.tabs.borrow_mut().push(path.clone());
                self.active.set(self.tabs.borrow().len() - 1);
                self.sync_tabs();
                self.open(path);
            }
        }
    }

    pub(super) fn switch_to(&self, i: usize) {
        if self.editor.busy() {
            return;
        }
        let path = {
            let tabs = self.tabs.borrow();
            if i >= tabs.len() || i == self.active.get() {
                return;
            }
            tabs[i].clone()
        };
        self.active.set(i);
        self.sync_tabs();
        self.open(path);
    }

    pub(super) fn step_tab(&self, delta: i32) {
        let n = self.tabs.borrow().len() as i32;
        if n > 1 {
            self.switch_to(((self.active.get() as i32 + delta).rem_euclid(n)) as usize);
        }
    }

    pub(super) fn close_tab(&self, i: usize) {
        if i >= self.tabs.borrow().len() {
            return;
        }
        let target = self.tabs.borrow()[i].clone();
        if !self.editor.confirm_close(&target) {
            return;
        }
        self.remember_current();
        let path = self.tabs.borrow_mut().remove(i);
        remember_closed(&mut self.closed.borrow_mut(), path);
        let n = self.tabs.borrow().len();
        let active = self.active.get();
        if n == 0 {
            self.active.set(0);
            self.close_doc();
        } else if i == active {
            let next = i.min(n - 1);
            self.active.set(next);
            let path = self.tabs.borrow()[next].clone();
            self.open(path);
        } else if i < active {
            self.active.set(active - 1);
        }
        self.sync_tabs();
    }

    /// Nema više otvorenih tabova: vrati početni ekran.
    pub(super) fn close_doc(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        self.shared.gen.fetch_add(1, Relaxed);
        self.shared.search.fetch_add(1, Relaxed);
        self.shared.sel.fetch_add(1, Relaxed);
        self.shared.doc.fetch_add(1, Relaxed);
        self.v.borrow_mut().reset_document();
        self.model.set_vec(vec![]);
        self.toc_model.set_vec(vec![]);
        self.reset_thumbnails(0);
        *self.cur_path.borrow_mut() = None;
        ui.set_has_doc(false);
        ui.set_dirty(false);
        ui.set_annotations(ModelRc::default());
        ui.set_ask_password(false);
        ui.set_doc_title("".into());
        ui.set_status_text("".into());
        self.clear_results();
        ui.set_search_info("".into());
        ui.set_page_count(0);
        ui.set_page_text("".into());
    }
}

fn remember_closed(history: &mut Vec<PathBuf>, path: PathBuf) {
    history.retain(|p| p != &path);
    if history.len() >= MAX_RECENT {
        history.remove(0);
    }
    history.push(path);
}

impl App {
    pub(super) fn reopen_tab(&self) {
        if self.editor.busy() {
            return;
        }
        let path = self.closed.borrow_mut().pop();
        if let Some(path) = path {
            self.open_tab(path);
        }
    }
    pub(super) fn drop_pdf(&self, path: PathBuf) {
        if path.is_file()
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        {
            self.open_tab(path);
        } else {
            self.toast("Prevuci PDF dokument");
        }
    }
}

#[test]
fn closed_tabs_are_unique_and_newest_first() {
    let mut history = vec![];
    for i in 0..50 {
        remember_closed(&mut history, PathBuf::from(i.to_string()));
    }
    remember_closed(&mut history, "35".into());
    assert_eq!(history.len(), MAX_RECENT);
    assert_eq!(history.pop(), Some("35".into()));
    assert_eq!(history.pop(), Some("49".into()));
}

fn reorder<T>(tabs: &mut Vec<T>, active: usize, from: usize, to: usize) -> usize {
    if from >= tabs.len() || to >= tabs.len() || from == to {
        return active;
    }
    let item = tabs.remove(from);
    tabs.insert(to, item);
    if active == from {
        to
    } else if from < active && active <= to {
        active - 1
    } else if to <= active && active < from {
        active + 1
    } else {
        active
    }
}
impl App {
    pub(super) fn move_tab(&self, from: usize, to: usize) {
        if self.editor.busy() {
            return;
        }
        let active = reorder(&mut self.tabs.borrow_mut(), self.active.get(), from, to);
        self.active.set(active);
        self.sync_tabs();
    }
}

#[test]
fn reorder_keeps_original_active_document() {
    for active in 0..5 {
        for from in 0..5 {
            for to in 0..5 {
                let mut tabs = vec![0, 1, 2, 3, 4];
                let index = reorder(&mut tabs, active, from, to);
                assert_eq!(tabs[to], from);
                assert_eq!(tabs[index], active);
            }
        }
    }
}
