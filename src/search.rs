use super::*;

impl App {
    // ---------- pretraga ----------

    pub(super) fn search_submit(&self, q: String) {
        let Some(ui) = self.ui.upgrade() else { return };
        let q = q.trim().to_string();
        if q.is_empty() {
            self.clear_search();
            return;
        }
        let (same, has_hits) = {
            let v = self.v.borrow();
            (v.query == q, !v.hits.is_empty())
        };
        if same && has_hits {
            self.step_hit(1);
            return;
        }
        if same && !self.v.borrow().search_done {
            return; // već traje
        }
        let id = self.shared.search.fetch_add(1, Relaxed) + 1;
        {
            let mut v = self.v.borrow_mut();
            v.query = q.clone();
            v.search_done = false;
        }
        self.reset_hits(); // ukloni stara isticanja
        ui.set_search_info("Tražim…".into());
        ui.set_show_results(true);
        ui.set_sidebar_visible(true);
        let _ = self.tx.send(Cmd::Search { query: q, id });
    }

    pub(super) fn on_search_batch(&self, id: u64, hits: Vec<Hit>, done: bool) {
        let Some(ui) = self.ui.upgrade() else { return };
        if id != self.shared.search.load(Relaxed) {
            return;
        }
        let mut v = self.v.borrow_mut();
        let first = v.hits.is_empty() && !hits.is_empty();
        let affected = v.append_hits(hits);
        v.search_done = done;
        // Radnik šalje sve pogotke iste strane u jednoj grupi.
        for page in &affected {
            let ids = &v.hits_by_page[page];
            self.results.push(SearchRow {
                page: *page as i32,
                first: ids[0] as i32,
                count: ids.len() as i32,
            });
        }
        ui.set_search_info(v.search_label());
        drop(v);
        self.update_rows(&affected);
        if first {
            self.show_hit();
        }
    }

    pub(super) fn clear_search(&self) {
        self.shared.search.fetch_add(1, Relaxed);
        {
            let mut v = self.v.borrow_mut();
            v.query.clear();
            v.search_done = false;
        }
        self.reset_hits();
        if let Some(ui) = self.ui.upgrade() {
            ui.set_search_info("".into());
        }
    }

    pub(super) fn clear_results(&self) {
        self.results.set_vec(vec![]);
        if let Some(ui) = self.ui.upgrade() {
            ui.set_show_results(false);
            ui.set_hit_page(-1);
        }
    }

    fn reset_hits(&self) {
        self.clear_results();
        let mut v = self.v.borrow_mut();
        let affected: Vec<_> = v.hits_by_page.drain().map(|(p, _)| p).collect();
        v.hits.clear();
        v.hit_cur = 0;
        drop(v);
        self.update_rows(&affected);
    }

    /// Ponovo izračunaj isticanja (pretraga + selekcija) za date strane.
    pub(super) fn update_rows(&self, pages: &[usize]) {
        let v = self.v.borrow();
        for &p in pages {
            if let Some(mut it) = self.model.row_data(p) {
                it.hits = hit_rects(&v, p);
                it.sel = sel_rects(&v, p);
                self.model.set_row_data(p, it);
            }
        }
    }

    pub(super) fn step_hit(&self, dir: i32) {
        let v = self.v.borrow();
        if v.hits.is_empty() {
            return;
        }
        let index = (v.hit_cur as i32 + dir).rem_euclid(v.hits.len() as i32) as usize;
        drop(v);
        self.select_hit(index);
    }

    pub(super) fn select_hit(&self, index: usize) {
        let old_page;
        {
            let mut v = self.v.borrow_mut();
            let n = v.hits.len();
            if index >= n {
                return;
            }
            old_page = v.hits[v.hit_cur].page;
            v.hit_cur = index;
        }
        self.update_rows(&[old_page]);
        self.show_hit();
    }

    /// Označi trenutni pogodak i skroluj do njega.
    pub(super) fn show_hit(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        {
            let v = self.v.borrow();
            if v.hits.is_empty() {
                return;
            }
            let h = &v.hits[v.hit_cur];
            ui.set_hit_page(h.page as i32);
            let (rw, rh) = v.raw[h.page];
            let r = &h.rects[0];
            let top_v = to_disp(v.rot, rw, rh, r[0], r[1])
                .1
                .min(to_disp(v.rot, rw, rh, r[2], r[3]).1);
            let s = v.scale();
            let y = v.tops[h.page] + top_v * s;
            ui.set_search_info(v.search_label());
            ui.set_scroll_y(-clamp_top(y - v.view_h * 0.35, v.content_h, v.view_h));
        }
        let page = self.v.borrow().hits[self.v.borrow().hit_cur].page;
        self.update_rows(&[page]);
        self.refresh();
    }
}
/// Pravougaonici isticanja pretrage za jednu stranu.
pub(super) fn hit_rects(v: &View, page: usize) -> ModelRc<HRect> {
    let Some(ids) = v.hits_by_page.get(&page) else {
        return ModelRc::default();
    };
    let mut out = Vec::new();
    for &gi in ids {
        for r in &v.hits[gi].rects {
            out.push(to_hrect(v, page, r, gi == v.hit_cur));
        }
    }
    ModelRc::from(Rc::new(VecModel::from(out)))
}

impl View {
    fn append_hits(&mut self, hits: Vec<Hit>) -> Vec<usize> {
        let mut affected = Vec::new();
        for hit in hits {
            if affected.last() != Some(&hit.page) {
                affected.push(hit.page);
            }
            self.hits_by_page
                .entry(hit.page)
                .or_default()
                .push(self.hits.len());
            self.hits.push(hit);
        }
        affected
    }
    fn search_label(&self) -> SharedString {
        if self.hits.is_empty() {
            return if self.search_done {
                "Nema"
            } else {
                "Tražim…"
            }
            .into();
        }
        let suffix = if self.search_done { "" } else { "…" };
        format!("{}/{}{suffix}", self.hit_cur + 1, self.hits.len()).into()
    }
}

#[test]
fn later_hits_keep_selected_result() {
    let mut v = View::new();
    let hit = |page| Hit {
        page,
        rects: vec![],
    };
    assert_eq!(v.append_hits(vec![hit(1), hit(1)]), vec![1]);
    v.hit_cur = 1;
    assert_eq!(v.append_hits(vec![hit(3)]), vec![3]);
    assert_eq!(v.hits_by_page[&3], vec![2]);
    assert_eq!(v.search_label().as_str(), "2/3…");
    v.search_done = true;
    assert_eq!(v.search_label().as_str(), "2/3");
}
