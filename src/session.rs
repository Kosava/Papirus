use super::*;

// ───────────────────────────── zapamćeno stanje ─────────────────────────────

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Fit {
    Width,
    Page,
    Custom,
}

impl Fit {
    pub(super) fn code(self) -> &'static str {
        match self {
            Fit::Width => "w",
            Fit::Page => "p",
            Fit::Custom => "c",
        }
    }
    pub(super) fn from_code(s: &str) -> Fit {
        match s {
            "p" => Fit::Page,
            "c" => Fit::Custom,
            _ => Fit::Width,
        }
    }
}

/// Poslednja pozicija u jednom fajlu (i mesto u listi skoro otvorenih).
#[derive(Clone)]
pub(super) struct Saved {
    pub(super) path: PathBuf,
    pub(super) page: usize,
    pub(super) ratio: f32, // koliki deo visine strane je skrolovan
    pub(super) zoom: f32,
    pub(super) fit: Fit,
}

impl Saved {
    pub(super) fn same_view(&self, o: &Saved) -> bool {
        self.path == o.path
            && self.page == o.page
            && (self.ratio - o.ratio).abs() < 0.002
            && (self.zoom - o.zoom).abs() < 0.002
            && self.fit == o.fit
    }
}

pub(super) fn state_file() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("papirus").join("recent.tsv"))
}

pub(super) fn load_saved() -> Vec<Saved> {
    let Some(file) = state_file() else {
        return vec![];
    };
    let Ok(text) = std::fs::read_to_string(file) else {
        return vec![];
    };
    parse_saved(&text)
}

fn parse_saved(text: &str) -> Vec<Saved> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.split('\t');
            let path = PathBuf::from(f.next()?);
            let page = f.next()?.parse().ok()?;
            let ratio = f.next()?.parse().ok()?;
            let zoom = f.next()?.parse().ok()?;
            let fit = Fit::from_code(f.next()?);
            Some(Saved {
                path,
                page,
                ratio,
                zoom,
                fit,
            })
        })
        .take(MAX_RECENT)
        .collect()
}

pub(super) fn store_saved(list: &[Saved]) {
    let Some(file) = state_file() else { return };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut out = String::new();
    for s in list {
        let p = s.path.to_string_lossy();
        if p.contains('\t') || p.contains('\n') {
            continue;
        }
        out.push_str(&format!(
            "{}\t{}\t{:.4}\t{:.3}\t{}\n",
            p,
            s.page,
            s.ratio,
            s.zoom,
            s.fit.code()
        ));
    }
    let tmp = file.with_extension("tmp");
    if std::fs::write(&tmp, out).is_ok() {
        let _ = std::fs::rename(&tmp, &file);
    }
}

impl App {
    // ---------- pamćenje pozicije i skoro otvoreni ----------

    /// Trenutna pozicija: (strana na vrhu, deo te strane koji je skrolovan).
    pub(super) fn anchor(&self) -> Option<(usize, f32)> {
        let ui = self.ui.upgrade()?;
        let v = self.v.borrow();
        if v.tops.is_empty() || v.tops.len() != v.sizes.len() {
            return None;
        }
        let top = -ui.get_scroll_y();
        let p = page_at(&v.tops, top);
        Some((
            p,
            ((top - v.tops[p]) / v.heights[p].max(1.0)).clamp(0.0, 1.0),
        ))
    }

    /// Upiši trenutni fajl (i njegovu poziciju) na vrh liste i sačuvaj na disk ako se nešto promenilo.
    pub(super) fn remember_current(&self) {
        let Some(path) = self.cur_path.borrow().clone() else {
            return;
        };
        let Some((page, ratio)) = self.anchor() else {
            return;
        };
        let snap = {
            let v = self.v.borrow();
            if v.sizes.is_empty() {
                return;
            }
            Saved {
                path,
                page,
                ratio,
                zoom: v.z,
                fit: v.fit,
            }
        };
        {
            let mut list = self.saved.borrow_mut();
            if list.first().map(|f| f.same_view(&snap)).unwrap_or(false) {
                return;
            }
            list.retain(|s| s.path != snap.path);
            list.insert(0, snap);
            list.truncate(MAX_RECENT);
            store_saved(&list);
        }
        self.refresh_recent();
    }

    pub(super) fn refresh_recent(&self) {
        let mut paths = Vec::new();
        let mut items = Vec::new();
        for s in self.saved.borrow().iter() {
            if !Path::new(&s.path).exists() {
                continue;
            }
            let name = s
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let dir = s
                .path
                .parent()
                .map(|d| d.to_string_lossy().into_owned())
                .unwrap_or_default();
            items.push(RecentItem {
                name: name.into(),
                dir: dir.into(),
            });
            paths.push(s.path.clone());
        }
        self.recent_model.set_vec(items);
        *self.recent_paths.borrow_mut() = paths;
    }

    pub(super) fn open_recent(&self, i: usize) {
        let path = self.recent_paths.borrow().get(i).cloned();
        if let Some(p) = path {
            self.open_tab(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_record_does_not_hide_next_document() {
        let saved = parse_saved("bad\nx\tbad\t0\t1\tw\nMoja knjiga.pdf\t42\t0.25\t1.5\tp\n");
        assert_eq!(saved.len(), 1);
        let s = &saved[0];
        assert_eq!(s.path, Path::new("Moja knjiga.pdf"));
        assert_eq!((s.page, s.ratio, s.zoom), (42, 0.25, 1.5));
        assert!(s.fit == Fit::Page);
    }
    #[test]
    fn recent_list_is_bounded() {
        assert_eq!(
            parse_saved(&"a.pdf\t0\t0\t1\tw\n".repeat(100)).len(),
            MAX_RECENT
        );
    }
    #[test]
    fn fit_codes_are_stable() {
        for mode in [Fit::Page, Fit::Width, Fit::Custom] {
            assert!(Fit::from_code(mode.code()) == mode);
        }
        assert!(Fit::from_code("?") == Fit::Width);
    }
}
