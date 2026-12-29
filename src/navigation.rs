use super::*;

/// Otvori spoljašnji link u podrazumevanom programu (samo bezbedne šeme).
pub(super) fn open_uri(uri: &str) {
    let ok = ["http://", "https://", "mailto:"]
        .iter()
        .any(|p| uri.to_ascii_lowercase().starts_with(p));
    if !ok {
        return;
    }
    let _ = std::process::Command::new("xdg-open")
        .arg(uri)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

impl App {
    // ---------- navigacija ----------

    pub(super) fn goto_page(&self, p: usize) {
        self.goto_dest(p, None);
    }

    /// Skoči na stranu; ako je dat `y_pt` (PDF tačke od dna), na tu visinu na strani.
    pub(super) fn goto_dest(&self, p: usize, y_pt: Option<f32>) {
        let Some(ui) = self.ui.upgrade() else { return };
        {
            let v = self.v.borrow();
            let n = v.sizes.len();
            if n == 0 {
                return;
            }
            let p = p.min(n - 1);
            let target = match y_pt.filter(|_| v.rot == 0) {
                Some(y) => {
                    let off = ((v.sizes[p].1 - y) * v.scale()).clamp(0.0, v.heights[p]);
                    v.tops[p] + off - 12.0
                }
                None => v.tops[p] - 4.0,
            };
            ui.set_scroll_y(-clamp_top(target, v.content_h, v.view_h));
        }
        self.refresh();
    }

    /// Skok koji se pamti u istoriji (linkovi, sadržaj) — vraćanje sa Alt+←.
    pub(super) fn jump_to(&self, page: usize, y_pt: Option<f32>) {
        if let Some(a) = self.anchor() {
            let mut v = self.v.borrow_mut();
            v.back.push(a);
            v.fwd.clear();
        }
        self.goto_dest(page, y_pt);
    }

    pub(super) fn history(&self, back: bool) {
        let Some(cur) = self.anchor() else { return };
        let target = {
            let mut v = self.v.borrow_mut();
            let t = if back { v.back.pop() } else { v.fwd.pop() };
            if t.is_some() {
                if back {
                    v.fwd.push(cur);
                } else {
                    v.back.push(cur);
                }
            }
            t
        };
        let Some((p, ratio)) = target else { return };
        let Some(ui) = self.ui.upgrade() else { return };
        {
            let v = self.v.borrow();
            if p >= v.tops.len() {
                return;
            }
            ui.set_scroll_y(-clamp_top(
                v.tops[p] + ratio * v.heights[p],
                v.content_h,
                v.view_h,
            ));
        }
        self.refresh();
    }

    pub(super) fn step_page(&self, delta: i32) {
        let target = {
            let v = self.v.borrow();
            let n = v.tops.len();
            if n == 0 {
                return;
            }
            let cur = v.current.min(n - 1);
            if delta > 0 {
                let mut p = cur;
                while p < n && v.tops[p] == v.tops[cur] {
                    p += 1;
                }
                p.min(n - 1)
            } else {
                let first = row_first(&v.tops, cur);
                if first == 0 {
                    0
                } else {
                    row_first(&v.tops, first - 1)
                }
            }
        };
        self.goto_page(target);
    }

    pub(super) fn cycle_spread(&self) {
        {
            let mut v = self.v.borrow_mut();
            v.spread = v.spread.next();
        }
        self.relayout(true);
    }

    pub(super) fn last_page(&self) {
        let n = self.v.borrow().sizes.len();
        if n > 0 {
            self.goto_page(n - 1);
        }
    }
}
