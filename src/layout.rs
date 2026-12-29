use super::*;

/// Raspored strana: jedna, dve uporedo, ili „knjiga" (prva strana sama, pa parovi).
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Spread {
    Off,
    Two,
    Book,
}

impl Spread {
    pub(super) fn next(self) -> Spread {
        match self {
            Spread::Off => Spread::Two,
            Spread::Two => Spread::Book,
            Spread::Book => Spread::Off,
        }
    }
    pub(super) fn label(self) -> &'static str {
        match self {
            Spread::Off => "1 str",
            Spread::Two => "2 str",
            Spread::Book => "Knjiga",
        }
    }
}

/// Redovi prikaza kao opsezi strana [početak, kraj).
fn build_rows(n: usize, spread: Spread) -> Vec<(usize, usize)> {
    let mut rows = Vec::new();
    let mut i = 0;
    while i < n {
        let take = match spread {
            Spread::Off => 1,
            Spread::Two => 2,
            Spread::Book => {
                if i == 0 {
                    1
                } else {
                    2
                }
            }
        };
        let end = (i + take).min(n);
        rows.push((i, end));
        i = end;
    }
    rows
}

/// Prva strana reda u kome je strana `p` (strane istog reda dele gornju ivicu).
pub(super) fn row_first(tops: &[f32], mut p: usize) -> usize {
    while p > 0 && tops[p - 1] == tops[p] {
        p -= 1;
    }
    p
}

/// PDF tačka (x, y od dna) -> tačka u prikazu (u, v od gornje leve ivice) za rotaciju `rot` × 90° udesno.
pub(super) fn to_disp(rot: u8, w: f32, h: f32, x: f32, y: f32) -> (f32, f32) {
    match rot % 4 {
        0 => (x, h - y),
        1 => (y, x),
        2 => (w - x, y),
        _ => (h - y, w - x),
    }
}

/// Obrnuto od `to_disp`.
pub(super) fn from_disp(rot: u8, w: f32, h: f32, u: f32, v: f32) -> (f32, f32) {
    match rot % 4 {
        0 => (u, h - v),
        1 => (v, u),
        2 => (w - u, v),
        _ => (w - v, h - u),
    }
}

/// Indeks strane čija je gornja ivica poslednja koja nije ispod `y`.
pub(super) fn page_at(tops: &[f32], y: f32) -> usize {
    if tops.is_empty() {
        return 0;
    }
    tops.partition_point(|&t| t <= y).saturating_sub(1)
}

/// Strana ispod tačke (x, y) u koordinatama sadržaja i položaj na njoj (px/scale = tačke prikaza).
pub(super) fn locate(v: &View, x: f32, y: f32, colw: f32) -> (usize, f32, f32) {
    let last = page_at(&v.tops, y);
    let first = row_first(&v.tops, last);
    let base = ((colw - v.content_w) / 2.0).max(0.0);
    let mut best = last;
    let mut best_d = f32::MAX;
    for q in first..=last {
        let l = base + v.xs[q];
        let r = l + v.widths[q];
        let d = if x < l {
            l - x
        } else if x > r {
            x - r
        } else {
            0.0
        };
        if d < best_d {
            best_d = d;
            best = q;
        }
    }
    let s = v.scale();
    (best, (x - base - v.xs[best]) / s, (y - v.tops[best]) / s)
}

pub(super) fn clamp_top(t: f32, content_h: f32, view_h: f32) -> f32 {
    t.clamp(0.0, (content_h - view_h).max(0.0))
}

/// Gde da bude gornja ivica prikaza posle `relayout`.
#[derive(Clone, Copy)]
pub(super) enum Anchor {
    Top,
    Keep,
    At(usize, f32),
}

impl App {
    // ---------- rotacija ----------

    pub(super) fn rotate(&self, delta: i32) {
        {
            let mut v = self.v.borrow_mut();
            if v.raw.is_empty() {
                return;
            }
            v.rot = ((v.rot as i32 + delta).rem_euclid(4)) as u8;
            v.recompute_sizes();
        }
        self.relayout(true);
    }
}
impl App {
    // ---------- raspored i zum ----------

    pub(super) fn relayout(&self, keep_anchor: bool) {
        self.relayout_at(if keep_anchor {
            Anchor::Keep
        } else {
            Anchor::Top
        });
    }

    pub(super) fn relayout_at(&self, at: Anchor) {
        let Some(ui) = self.ui.upgrade() else { return };
        {
            let mut v = self.v.borrow_mut();
            let n = v.sizes.len();
            if n == 0 {
                return;
            }
            if ui.get_view_width() > 50.0 && ui.get_view_height() > 50.0 {
                v.view_w = ui.get_view_width();
                v.view_h = ui.get_view_height();
            }

            // Zapamti šta je bilo na vrhu ekrana da bismo to zadržali posle zuma.
            let (anchor, ratio) = match at {
                Anchor::Keep if !v.tops.is_empty() => {
                    let old_top = -ui.get_scroll_y();
                    let p = page_at(&v.tops, old_top);
                    (p, ((old_top - v.tops[p]) / v.heights[p].max(1.0)).max(0.0))
                }
                Anchor::At(p, r) => (p.min(n - 1), r),
                _ => (0, 0.0),
            };

            let avail_w = (v.view_w - 2.0 * MARGIN - SCROLLBAR).max(100.0);
            let avail_h = (v.view_h - 2.0 * MARGIN).max(100.0);
            let rows = build_rows(n, v.spread);
            let row_w_pt =
                |v: &View, r: &(usize, usize)| (r.0..r.1).map(|i| v.sizes[i].0).sum::<f32>();
            let row_h_pt = |v: &View, r: &(usize, usize)| {
                (r.0..r.1).map(|i| v.sizes[i].1).fold(1.0_f32, f32::max)
            };
            let fit_w = |v: &View, r: &(usize, usize)| {
                (avail_w - GAP * (r.1 - r.0 - 1) as f32) / (row_w_pt(v, r) * PT_TO_PX)
            };
            match v.fit {
                Fit::Width => {
                    v.z = rows.iter().map(|r| fit_w(&v, r)).fold(f32::MAX, f32::min);
                }
                Fit::Page => {
                    let cur = v.current.min(n - 1);
                    let r = rows
                        .iter()
                        .find(|r| cur >= r.0 && cur < r.1)
                        .copied()
                        .unwrap_or((0, 1));
                    v.z = fit_w(&v, &r).min(avail_h / (row_h_pt(&v, &r) * PT_TO_PX));
                }
                Fit::Custom => {}
            }
            v.z = v.z.clamp(MIN_ZOOM, MAX_ZOOM);

            let s = v.scale();
            let mut y = MARGIN;
            let mut tops = vec![0.0; n];
            let mut widths = vec![0.0; n];
            let mut heights = vec![0.0; n];
            let mut xs = vec![0.0; n];
            let mut row_px_w = Vec::with_capacity(rows.len());
            for r in &rows {
                let mut row_h = 0.0_f32;
                for i in r.0..r.1 {
                    tops[i] = y;
                    widths[i] = v.sizes[i].0 * s;
                    heights[i] = v.sizes[i].1 * s;
                    row_h = row_h.max(heights[i]);
                }
                row_px_w.push(
                    (r.0..r.1).map(|i| widths[i]).sum::<f32>() + GAP * (r.1 - r.0 - 1) as f32,
                );
                y += row_h + GAP;
            }
            let max_row = row_px_w.iter().cloned().fold(0.0_f32, f32::max);
            for (r, rw) in rows.iter().zip(&row_px_w) {
                let mut x = MARGIN + (max_row - rw) / 2.0;
                for i in r.0..r.1 {
                    xs[i] = x;
                    x += widths[i] + GAP;
                }
            }
            v.content_h = y - GAP + MARGIN;
            let content_w = max_row + 2.0 * MARGIN;
            v.content_w = content_w;
            v.tops = tops;
            v.widths = widths;
            v.heights = heights;
            v.xs = xs;

            // Postojeće slike ostaju (razvučene) dok ne stignu nove — nema belog treptanja.
            for i in 0..n {
                let Some(mut it) = self.model.row_data(i) else {
                    continue;
                };
                it.x = v.xs[i];
                it.y = v.tops[i];
                it.w = v.widths[i];
                it.h = v.heights[i];
                it.hits = hit_rects(&v, i);
                it.sel = sel_rects(&v, i);
                self.model.set_row_data(i, it);
            }
            v.have.iter_mut().for_each(|x| *x = 0);
            v.req.iter_mut().for_each(|x| *x = 0);
            self.shared.gen.fetch_add(1, Relaxed);

            ui.set_content_width(content_w);
            ui.set_content_height(v.content_h);
            ui.set_spread_text(v.spread.label().into());
            ui.set_zoom_text(format!("{}%", (v.z * 100.0).round() as i32).into());
            ui.set_fit_mode(
                match v.fit {
                    Fit::Width => "width",
                    Fit::Page => "page",
                    Fit::Custom => "custom",
                }
                .into(),
            );

            let target = v.tops[anchor] + ratio * v.heights[anchor];
            ui.set_scroll_y(-clamp_top(target, v.content_h, v.view_h));
        }
        self.refresh();
    }

    pub(super) fn set_fit(&self, fit: Fit) {
        self.v.borrow_mut().fit = fit;
        self.relayout(true);
    }

    pub(super) fn zoom_step(&self, factor: f32) {
        {
            let mut v = self.v.borrow_mut();
            if v.sizes.is_empty() {
                return;
            }
            v.z = (v.z * factor).clamp(MIN_ZOOM, MAX_ZOOM);
            v.fit = Fit::Custom;
        }
        self.relayout(true);
    }

    pub(super) fn zoom_100(&self) {
        {
            let mut v = self.v.borrow_mut();
            v.z = 1.0;
            v.fit = Fit::Custom;
        }
        self.relayout(true);
    }

    pub(super) fn on_resized(&self, w: f32, h: f32) {
        let relayout = {
            let mut v = self.v.borrow_mut();
            let changed = (v.view_w - w).abs() > 0.5 || (v.view_h - h).abs() > 0.5;
            v.view_w = w;
            v.view_h = h;
            changed && v.fit != Fit::Custom && !v.sizes.is_empty()
        };
        if relayout {
            self.relayout(true);
        } else {
            self.refresh();
        }
    }

    // ---------- lazy render ----------
}
/// Pravougaonik iz PDF tačaka u logičke px relativno na stranu.
pub(super) fn to_hrect(v: &View, page: usize, r: &[f32; 4], current: bool) -> HRect {
    let s = v.scale();
    let (rw, rh) = v.raw[page];
    let (u0, v0) = to_disp(v.rot, rw, rh, r[0], r[1]);
    let (u1, v1) = to_disp(v.rot, rw, rh, r[2], r[3]);
    HRect {
        x: u0.min(u1) * s,
        y: v0.min(v1) * s,
        w: (u1 - u0).abs() * s,
        h: (v1 - v0).abs() * s,
        current,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn book_cover_and_unpaired_last_page() {
        assert_eq!(
            build_rows(6, Spread::Book),
            [(0, 1), (1, 3), (3, 5), (5, 6)]
        );
    }
    #[test]
    fn two_page_odd_count() {
        assert_eq!(build_rows(3, Spread::Two), [(0, 2), (2, 3)]);
    }
    #[test]
    fn rows_cover_each_page_once() {
        for mode in [Spread::Off, Spread::Two, Spread::Book] {
            for n in 0..100 {
                let pages = build_rows(n, mode).into_iter().flat_map(|(a, b)| a..b);
                assert!(pages.eq(0..n));
            }
        }
    }
    #[test]
    fn rotated_pointer_round_trip() {
        for rot in 0..4 {
            let (u, v) = to_disp(rot, 600., 800., 25., 100.);
            assert_eq!(from_disp(rot, 600., 800., u, v), (25., 100.));
        }
    }
    #[test]
    fn scroll_limits() {
        assert_eq!(clamp_top(50., 300., 500.), 0.);
        assert_eq!(clamp_top(-1., 900., 500.), 0.);
        assert_eq!(clamp_top(800., 900., 500.), 400.);
    }
    #[test]
    fn exact_page_boundary() {
        assert_eq!(page_at(&[8., 508.], 507.), 0);
        assert_eq!(page_at(&[8., 508.], 508.), 1);
    }
}
