use super::*;

impl App {
    // ---------- otvaranje ----------

    pub(super) fn open(&self, path: PathBuf) {
        let Some(ui) = self.ui.upgrade() else { return };
        let path = std::fs::canonicalize(&path).unwrap_or(path);
        self.remember_current();
        self.end_show();
        self.reload.set(None);
        *self.watch.borrow_mut() = preferences::Watch::new(&path);
        *self.restore.borrow_mut() = self.saved.borrow().iter().find(|s| s.path == path).cloned();
        *self.cur_path.borrow_mut() = Some(path.clone());

        self.shared.gen.fetch_add(1, Relaxed);
        self.shared.search.fetch_add(1, Relaxed);
        self.shared.sel.fetch_add(1, Relaxed);
        let doc = self.shared.doc.fetch_add(1, Relaxed) + 1;
        self.reset_thumbnails(0);
        self.pending_pw.borrow_mut().take();
        self.v.borrow_mut().reset_document();
        self.model.set_vec(vec![]);
        self.toc_model.set_vec(vec![]);
        ui.set_has_doc(false);
        ui.set_drag_active(false);
        ui.set_cursor_kind(0);
        ui.set_ask_password(false);
        self.clear_results();
        ui.set_search_info("".into());
        ui.set_status_text("Otvaram…".into());
        let draft = self.editor.draft(&path);
        ui.set_dirty(draft.is_some());
        ui.set_annotations(ModelRc::default());
        ui.set_dialog(0);
        let _ = self.tx.send(Cmd::Open(path, None, doc, draft));
    }

    pub(super) fn need_password(&self, path: PathBuf, retry: bool) {
        let Some(ui) = self.ui.upgrade() else { return };
        *self.pending_pw.borrow_mut() = Some(path.clone());
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let msg = if retry {
            format!("Pogrešna lozinka za „{name}“. Pokušaj ponovo:")
        } else {
            format!("„{name}“ je zaštićen lozinkom:")
        };
        ui.set_status_text(msg.into());
        ui.set_ask_password(true);
    }

    pub(super) fn submit_password(&self, pw: String) {
        let Some(path) = self.pending_pw.borrow().clone() else {
            return;
        };
        if let Some(ui) = self.ui.upgrade() {
            ui.set_ask_password(false);
            ui.set_status_text("Otvaram…".into());
        }
        let _ = self.tx.send(Cmd::Open(
            path,
            Some(pw),
            self.shared.doc.load(Relaxed),
            None,
        ));
    }
}
impl App {
    pub(super) fn show_error(&self, msg: String) {
        if let Some(ui) = self.ui.upgrade() {
            ui.set_status_text(msg.into());
        }
    }

    pub(super) fn on_opened(&self, title: String, sizes: Vec<(f32, f32)>, toc: Vec<TocEntry>) {
        let Some(ui) = self.ui.upgrade() else { return };
        let n = sizes.len();
        if n == 0 {
            self.show_error("PDF nema nijednu stranu".into());
            return;
        }
        let reload = self.reload.take();
        let restore = self.restore.borrow_mut().take();
        {
            let mut v = self.v.borrow_mut();
            v.raw = sizes.clone();
            v.sizes = sizes;
            if let Some((rot, _, _)) = reload {
                v.rot = rot;
                v.recompute_sizes();
            }
            v.have = vec![0; n];
            v.req = vec![0; n];
            v.links = vec![None; n];
            v.links_req = vec![false; n];
            v.fit = Fit::Width;
            if let Some(r) = &restore {
                v.fit = r.fit;
                if r.fit == Fit::Custom {
                    v.z = r.zoom.clamp(MIN_ZOOM, MAX_ZOOM);
                }
                v.current = r.page.min(n - 1);
            }
        }
        self.model.set_vec(vec![PageItem::default(); n]);

        let has_toc = !toc.is_empty();
        self.toc_model.set_vec(
            toc.into_iter()
                .map(|e| TocItem {
                    title: SharedString::from(e.title),
                    page: e.page as i32,
                    depth: e.depth as i32,
                })
                .collect::<Vec<_>>(),
        );

        ui.set_doc_title(title.into());
        ui.set_page_count(n as i32);
        self.reset_thumbnails(n);
        self.refresh_marks();
        ui.set_show_thumbs(!has_toc || reload.is_some_and(|r| r.2));
        ui.set_has_doc(true);
        ui.set_status_text("".into());
        ui.set_sidebar_visible(reload.map_or(has_toc, |r| r.1));
        ui.set_scroll_y(0.0);
        match restore {
            Some(r) => self.relayout_at(Anchor::At(r.page.min(n - 1), r.ratio.clamp(0.0, 1.0))),
            None => self.relayout(false),
        }
        self.remember_current();
    }
}
impl App {
    // ---------- komande iz UI ----------

    pub(super) fn command(&self, cmd: &str) {
        let Some(ui) = self.ui.upgrade() else { return };
        match cmd {
            "open" => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("PDF", &["pdf"])
                    .pick_file()
                {
                    self.open_tab(path);
                }
            }
            "presentation" | "slide-next" | "slide-prev" | "slide-first" | "slide-last" => {
                self.present(cmd)
            }
            "slide-close" => self.end_show(),
            "highlight" if ui.get_has_doc() => self.highlight(),
            "save-copy" => self.save_copy(),
            "annotations" => self.note_action("list", 0, 0, String::new()),
            "settings" => self.save_preferences(),
            "theme" => self.toggle_theme(),
            "bookmark" => self.bookmark(),
            "github" => open_uri(env!("CARGO_PKG_REPOSITORY")),
            "reopen-tab" => self.reopen_tab(),
            "invert" => {
                ui.set_inverted(!ui.get_inverted());
                self.save_preferences();
                if ui.get_has_doc() {
                    self.relayout(true);
                }
            }
            "zoom-in" => self.zoom_step(1.25),
            "zoom-out" => self.zoom_step(1.0 / 1.25),
            "zoom-100" => self.zoom_100(),
            "fit-width" => self.set_fit(Fit::Width),
            "fit-page" => self.set_fit(Fit::Page),
            "next-page" => self.step_page(1),
            "prev-page" => self.step_page(-1),
            "first" => self.goto_page(0),
            "last" => self.last_page(),
            "next-hit" => self.step_hit(1),
            "prev-hit" => self.step_hit(-1),
            "copy" => self.copy_selection(),
            "select-all" => self.select_all(),
            "print" => self.open_print(),
            "spread" => self.cycle_spread(),
            "rotate-cw" => self.rotate(1),
            "rotate-ccw" => self.rotate(-1),
            "next-tab" => self.step_tab(1),
            "prev-tab" => self.step_tab(-1),
            "close-tab" => {
                let a = self.active.get();
                self.close_tab(a);
            }
            "back" => self.history(true),
            "forward" => self.history(false),
            "fullscreen" => {
                let fs = !ui.window().is_fullscreen();
                ui.window().set_fullscreen(fs);
                ui.set_chrome_visible(!fs);
            }
            "escape" => {
                if ui.get_print_open() {
                    ui.set_print_open(false);
                } else if ui.window().is_fullscreen() {
                    ui.window().set_fullscreen(false);
                    ui.set_chrome_visible(true);
                } else {
                    self.clear_search();
                    self.clear_selection();
                }
            }
            _ => {}
        }
    }
}
