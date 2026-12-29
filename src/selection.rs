use super::*;

// ───────────────────────────── tekst strane (selekcija) ─────────────────────────────

/// Jedan znak sa strane i njegov okvir [left, bottom, right, top] u PDF tačkama.
#[derive(Clone)]
pub(super) struct TChar {
    ch: char,
    b: [f32; 4],
}

impl TChar {
    /// Znak koji ima smislen okvir (preskače generisane prelome redova i sl.).
    fn usable(&self) -> bool {
        self.ch >= ' ' && self.b[2] > self.b[0] && self.b[3] > self.b[1]
    }
}

/// Keš znakova po strani, da pomeranje miša pri selekciji ne zove PDFium svaki put.
#[derive(Default)]
pub(super) struct TextCache {
    map: HashMap<usize, Vec<TChar>>,
}

impl TextCache {
    pub(super) fn clear(&mut self) {
        self.map.clear();
    }

    pub(super) fn get(&mut self, doc: &PdfDocument, page: usize) -> &Vec<TChar> {
        if !self.map.contains_key(&page) {
            if self.map.len() >= 16 {
                self.map.clear();
            }
            self.map.insert(page, load_chars(doc, page));
        }
        &self.map[&page]
    }
}

fn load_chars(doc: &PdfDocument, page: usize) -> Vec<TChar> {
    let Ok(p) = doc.pages().get(page as PdfPageIndex) else {
        return vec![];
    };
    let Ok(text) = p.text() else { return vec![] };
    text.chars()
        .iter()
        .map(|c| {
            let ch = c.unicode_char().unwrap_or('\u{0}');
            let b = c
                .loose_bounds()
                .map(|r| {
                    [
                        r.left().value,
                        r.bottom().value,
                        r.right().value,
                        r.top().value,
                    ]
                })
                .unwrap_or([0.0; 4]);
            TChar { ch, b }
        })
        .collect()
}

/// Znak najbliži tački (x, y): (indeks, x sredine znaka, kvadrat rastojanja u tačkama).
fn nearest_char(chars: &[TChar], x: f32, y: f32) -> Option<(usize, f32, f32)> {
    let mut best: Option<(usize, f32, f32)> = None;
    for (i, c) in chars.iter().enumerate() {
        if !c.usable() {
            continue;
        }
        let [l, b, r, t] = c.b;
        let dx = if x < l {
            l - x
        } else if x > r {
            x - r
        } else {
            0.0
        };
        let dy = if y < b {
            b - y
        } else if y > t {
            y - t
        } else {
            0.0
        };
        let d = dx * dx + 16.0 * dy * dy; // red se bira pre kolone
        if best.map(|(_, _, bd)| d < bd).unwrap_or(true) {
            best = Some((i, (l + r) / 2.0, d));
        }
    }
    best
}

/// Pozicija kursora (između znakova) najbliža tački (x, y).
pub(super) fn caret_at(chars: &[TChar], x: f32, y: f32) -> usize {
    match nearest_char(chars, x, y) {
        Some((i, cx, _)) => {
            if x > cx {
                i + 1
            } else {
                i
            }
        }
        None => 0,
    }
}

/// Opseg znakova reči ispod tačke (x, y); None ako tu nema teksta.
pub(super) fn word_at(chars: &[TChar], x: f32, y: f32) -> Option<(usize, usize)> {
    let (i, _, d) = nearest_char(chars, x, y)?;
    if d > 20.0 * 20.0 {
        return None; // klik daleko od bilo kog teksta
    }
    let is_word = |c: &TChar| c.ch.is_alphanumeric() || c.ch == '_';
    if !is_word(&chars[i]) {
        return if chars[i].ch.is_whitespace() {
            None
        } else {
            Some((i, i + 1))
        };
    }
    let (mut lo, mut hi) = (i, i + 1);
    while lo > 0 && is_word(&chars[lo - 1]) {
        lo -= 1;
    }
    while hi < chars.len() && is_word(&chars[hi]) {
        hi += 1;
    }
    Some((lo, hi))
}

/// Spoji susedne znakove istog reda u jedan pravougaonik (za isticanje selekcije).
pub(super) fn line_rects(chars: &[TChar]) -> Vec<[f32; 4]> {
    let mut out: Vec<[f32; 4]> = Vec::new();
    for c in chars.iter().filter(|c| c.usable()) {
        let b = c.b;
        if let Some(last) = out.last_mut() {
            let h_last = last[3] - last[1];
            let h_new = b[3] - b[1];
            let overlap = (last[3].min(b[3]) - last[1].max(b[1])).max(0.0);
            let same_line = overlap > 0.5 * h_last.min(h_new);
            let gap = b[0] - last[2];
            let h = h_last.max(h_new);
            if same_line && gap > -h * 0.5 && gap < h * 1.5 {
                last[0] = last[0].min(b[0]);
                last[1] = last[1].min(b[1]);
                last[2] = last[2].max(b[2]);
                last[3] = last[3].max(b[3]);
                continue;
            }
        }
        out.push(b);
    }
    out
}

pub(super) fn append_text(out: &mut String, chars: &[TChar]) {
    for c in chars {
        match c.ch {
            '\n' => out.push('\n'),
            '\r' | '\u{0}' => {}
            ch if ch >= ' ' => out.push(ch),
            _ => {}
        }
    }
}

impl App {
    // ---------- miš: linkovi i selekcija ----------

    /// Događaj miša iz UI: kind 0 = pritisak, 1 = pomeranje, 2 = otpuštanje, 3 = prekid.
    /// (x, y) su koordinate sadržaja, `colw` širina kolone sa stranama.
    pub(super) fn on_pointer(&self, kind: i32, x: f32, y: f32, colw: f32) {
        let Some(ui) = self.ui.upgrade() else { return };

        if kind == 3 {
            let was = {
                let mut v = self.v.borrow_mut();
                v.press_link = None;
                std::mem::replace(&mut v.dragging, false)
            };
            if was {
                ui.set_drag_active(false);
            }
            return;
        }

        // Gde je miš: strana, tačka na strani (PDF tačke) i link ispod njega.
        let (page, pt, link) = {
            let v = self.v.borrow();
            if v.sizes.is_empty() || v.tops.len() != v.sizes.len() {
                return;
            }
            let (p, du, dv) = locate(&v, x, y, colw);
            let (px, py) = from_disp(v.rot, v.raw[p].0, v.raw[p].1, du, dv);
            let inside = du >= 0.0 && du <= v.sizes[p].0 && dv >= 0.0 && dv <= v.sizes[p].1;
            let link = if inside { link_at(&v, p, px, py) } else { None };
            (
                p,
                SelPt::Point {
                    page: p,
                    x: px,
                    y: py,
                },
                link,
            )
        };

        match kind {
            0 => {
                if let Some(t) = link {
                    self.v.borrow_mut().press_link = Some(t);
                    return;
                }
                self.clear_selection();
                let mut v = self.v.borrow_mut();
                v.sel_a = Some(pt);
                v.sel_b = Some(pt);
                v.dragging = true;
                drop(v);
                ui.set_drag_active(true);
            }
            1 => {
                let dragging = self.v.borrow().dragging;
                if dragging {
                    self.v.borrow_mut().sel_b = Some(pt);
                    self.send_selection();
                } else {
                    let hover = link.is_some();
                    let changed = {
                        let mut v = self.v.borrow_mut();
                        std::mem::replace(&mut v.hover_link, hover) != hover
                    };
                    if changed {
                        ui.set_cursor_kind(hover as i32);
                    }
                }
            }
            2 => {
                let (dragging, press) = {
                    let mut v = self.v.borrow_mut();
                    (
                        std::mem::replace(&mut v.dragging, false),
                        v.press_link.take(),
                    )
                };
                if dragging {
                    ui.set_drag_active(false);
                    self.v.borrow_mut().sel_b = Some(pt);
                    self.send_selection();
                } else if let (Some(t), true) = (press, link.is_some()) {
                    self.follow_link(t);
                }
                let _ = page;
            }
            _ => {}
        }
    }

    /// Dvoklik: selektuj reč ispod miša.
    pub(super) fn on_double_click(&self, x: f32, y: f32, colw: f32) {
        let (page, px, py, on_link) = {
            let v = self.v.borrow();
            if v.sizes.is_empty() || v.tops.len() != v.sizes.len() {
                return;
            }
            let (p, du, dv) = locate(&v, x, y, colw);
            let (px, py) = from_disp(v.rot, v.raw[p].0, v.raw[p].1, du, dv);
            (p, px, py, link_at(&v, p, px, py).is_some())
        };
        if on_link {
            return;
        }
        let id = self.shared.sel.fetch_add(1, Relaxed) + 1;
        let doc = self.shared.doc.load(Relaxed);
        let _ = self.tx.send(Cmd::SelectWord {
            page,
            x: px,
            y: py,
            id,
            doc,
        });
    }

    pub(super) fn follow_link(&self, t: LinkTarget) {
        match t {
            LinkTarget::Page { page, y } => self.jump_to(page, y),
            LinkTarget::Uri(u) => open_uri(&u),
        }
    }

    /// Pošalji radniku trenutni opseg selekcije (ili obriši ako je prekratak).
    pub(super) fn send_selection(&self) {
        let (a, b) = {
            let v = self.v.borrow();
            match (v.sel_a, v.sel_b) {
                (Some(a), Some(b)) => (a, b),
                _ => return,
            }
        };
        if let (
            SelPt::Point {
                page: pa,
                x: xa,
                y: ya,
            },
            SelPt::Point {
                page: pb,
                x: xb,
                y: yb,
            },
        ) = (a, b)
        {
            if pa == pb && (xa - xb).abs() < 1.5 && (ya - yb).abs() < 1.5 {
                self.clear_selection_visuals();
                return;
            }
        }
        let id = self.shared.sel.fetch_add(1, Relaxed) + 1;
        let doc = self.shared.doc.load(Relaxed);
        let _ = self.tx.send(Cmd::Select { a, b, id, doc });
    }

    pub(super) fn clear_selection(&self) {
        self.shared.sel.fetch_add(1, Relaxed);
        {
            let mut v = self.v.borrow_mut();
            v.sel_a = None;
            v.sel_b = None;
            v.dragging = false;
        }
        self.clear_selection_visuals();
    }

    pub(super) fn clear_selection_visuals(&self) {
        let pages: Vec<usize> = {
            let mut v = self.v.borrow_mut();
            v.sel_text.clear();
            let keys = v.sel_rects.keys().copied().collect();
            v.sel_rects.clear();
            keys
        };
        self.update_rows(&pages);
    }

    pub(super) fn on_selected(
        &self,
        id: u64,
        doc: u64,
        rects: Vec<(usize, Vec<[f32; 4]>)>,
        text: String,
    ) {
        if id != self.shared.sel.load(Relaxed) || doc != self.shared.doc.load(Relaxed) {
            return;
        }
        let mut pages: Vec<usize>;
        {
            let mut v = self.v.borrow_mut();
            pages = v.sel_rects.keys().copied().collect();
            v.sel_rects = rects.into_iter().collect();
            pages.extend(v.sel_rects.keys().copied());
            v.sel_text = text;
        }
        self.update_rows(&pages);
    }

    pub(super) fn select_all(&self) {
        if self.v.borrow().sizes.is_empty() {
            return;
        }
        {
            let mut v = self.v.borrow_mut();
            v.sel_a = Some(SelPt::DocStart);
            v.sel_b = Some(SelPt::DocEnd);
        }
        self.send_selection();
    }

    pub(super) fn copy_selection(&self) {
        let text = self.v.borrow().sel_text.clone();
        if text.is_empty() {
            return;
        }
        if let Some(ui) = self.ui.upgrade() {
            ui.invoke_copy_text(text.into());
        }
    }
}
/// Link na datoj tački strane (PDF tačke).
fn link_at(v: &View, page: usize, x: f32, y: f32) -> Option<LinkTarget> {
    v.links
        .get(page)?
        .as_ref()?
        .iter()
        .find(|l| x >= l.rect[0] && x <= l.rect[2] && y >= l.rect[1] && y <= l.rect[3])
        .map(|l| l.target.clone())
}

/// Pravougaonici selekcije za jednu stranu.
pub(super) fn sel_rects(v: &View, page: usize) -> ModelRc<HRect> {
    let Some(rs) = v.sel_rects.get(&page) else {
        return ModelRc::default();
    };
    let out: Vec<HRect> = rs.iter().map(|r| to_hrect(v, page, r, false)).collect();
    ModelRc::from(Rc::new(VecModel::from(out)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn chars(text: &str) -> Vec<TChar> {
        text.chars()
            .enumerate()
            .map(|(i, ch)| {
                let x = i as f32 * 10.;
                TChar {
                    ch,
                    b: [x, 0., x + 9., 12.],
                }
            })
            .collect()
    }
    #[test]
    fn double_click_selects_unicode_word() {
        let line = chars("Čaj, чај");
        assert_eq!(word_at(&line, 14., 6.), Some((0, 3)));
        assert_eq!(word_at(&line, 64., 6.), Some((5, 8)));
        assert_eq!(word_at(&line, 34., 6.), Some((3, 4)));
    }
    #[test]
    fn far_click_selects_nothing() {
        assert_eq!(word_at(&chars("abc"), 200., 6.), None);
        assert_eq!(word_at(&[], 0., 0.), None);
    }
    #[test]
    fn copy_normalizes_line_breaks() {
        let mut out = String::new();
        append_text(&mut out, &chars("Prvi\r\nDrugi\0"));
        assert_eq!(out, "Prvi\nDrugi");
    }
}
