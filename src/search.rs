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
        self.apply_hits(vec![]); // ukloni stara isticanja
        ui.set_search_info("Tražim…".into());
        let _ = self.tx.send(Cmd::Search { query: q, id });
    }

    pub(super) fn on_search_done(&self, id: u64, hits: Vec<Hit>) {
        let Some(ui) = self.ui.upgrade() else { return };
        if id != self.shared.search.load(Relaxed) {
            return;
        }
        let empty = hits.is_empty();
        {
            let mut v = self.v.borrow_mut();
            v.search_done = true;
            v.hit_cur = 0;
        }
        self.apply_hits(hits);
        if empty {
            ui.set_search_info("Nema".into());
        } else {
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
        self.apply_hits(vec![]);
        if let Some(ui) = self.ui.upgrade() {
            ui.set_search_info("".into());
        }
    }

    /// Zameni skup pogodaka i osveži isticanje na pogođenim stranama.
    pub(super) fn apply_hits(&self, hits: Vec<Hit>) {
        let mut affected: Vec<usize> = Vec::new();
        {
            let mut v = self.v.borrow_mut();
            affected.extend(v.hits_by_page.keys().copied());
            let mut by_page: HashMap<usize, Vec<usize>> = HashMap::new();
            for (i, h) in hits.iter().enumerate() {
                by_page.entry(h.page).or_default().push(i);
            }
            affected.extend(by_page.keys().copied());
            v.hits = hits;
            v.hits_by_page = by_page;
            v.hit_cur = 0;
        }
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
        let old_page;
        {
            let mut v = self.v.borrow_mut();
            let n = v.hits.len();
            if n == 0 {
                return;
            }
            old_page = v.hits[v.hit_cur].page;
            v.hit_cur = ((v.hit_cur as i32 + dir).rem_euclid(n as i32)) as usize;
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
            let (rw, rh) = v.raw[h.page];
            let r = &h.rects[0];
            let top_v = to_disp(v.rot, rw, rh, r[0], r[1])
                .1
                .min(to_disp(v.rot, rw, rh, r[2], r[3]).1);
            let s = v.scale();
            let y = v.tops[h.page] + top_v * s;
            ui.set_search_info(format!("{}/{}", v.hit_cur + 1, v.hits.len()).into());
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
