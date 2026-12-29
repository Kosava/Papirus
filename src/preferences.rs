use super::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::time::SystemTime;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Preferences {
    window_size: Option<(f32, f32)>,
    restore_tabs: bool,
    auto_reload: bool,
    dark: Option<bool>,
    inverted: bool,
    tabs: Vec<PathBuf>,
    active: Option<PathBuf>,
    bookmarks: BTreeMap<PathBuf, BTreeSet<usize>>,
}

impl Preferences {
    fn normal_size(&self) -> Option<slint::LogicalSize> {
        self.window_size
            .filter(|(w, h)| (640.0..=16384.0).contains(w) && (360.0..=16384.0).contains(h))
            .map(|(w, h)| slint::LogicalSize::new(w, h))
    }
    pub(super) fn load() -> Self {
        state_file()
            .and_then(|p| fs::read(p.with_file_name("settings.json")).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }
    fn write(&self) -> std::io::Result<()> {
        let file = state_file()
            .ok_or(std::io::ErrorKind::NotFound)?
            .with_file_name("settings.json");
        fs::create_dir_all(file.parent().unwrap())?;
        let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, file)
    }
    fn save_tabs(&mut self, tabs: &[PathBuf], active: usize) {
        self.tabs.clear();
        self.active = None;
        if self.restore_tabs {
            self.tabs.extend_from_slice(tabs);
            self.active = tabs.get(active).cloned();
        }
    }
    fn startup(&self) -> (Vec<PathBuf>, usize) {
        let mut tabs = Vec::new();
        if self.restore_tabs {
            for path in &self.tabs {
                if path.is_file() && !tabs.contains(path) {
                    tabs.push(path.clone());
                }
            }
        }
        let active = tabs
            .iter()
            .position(|p| Some(p) == self.active.as_ref())
            .unwrap_or(0);
        (tabs, active)
    }
    fn toggle(&mut self, path: PathBuf, page: usize) -> bool {
        let pages = self.bookmarks.entry(path.clone()).or_default();
        if pages.insert(page) {
            return true;
        }
        pages.remove(&page);
        if pages.is_empty() {
            self.bookmarks.remove(&path);
        }
        false
    }
}

#[derive(Default)]
pub(super) struct Watch {
    loaded: Option<(SystemTime, u64)>,
    pending: Option<(SystemTime, u64)>,
}
fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let m = fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}
impl Watch {
    pub(super) fn new(path: &Path) -> Self {
        Self {
            loaded: stamp(path),
            pending: None,
        }
    }
    fn changed(&mut self, current: Option<(SystemTime, u64)>) -> bool {
        if current == self.loaded || current.is_none_or(|(_, len)| len == 0) {
            self.pending = None;
            return false;
        }
        if self.pending != current {
            self.pending = current;
            return false;
        }
        self.loaded = current;
        self.pending = None;
        true
    }
}

impl App {
    pub(super) fn init_preferences(&self, ui: &AppWindow) {
        let prefs = self.prefs.borrow();
        if let Some(size) = prefs.normal_size() {
            ui.window().set_size(size);
        }
        ui.set_version(env!("CARGO_PKG_VERSION").into());
        ui.set_restore_tabs(prefs.restore_tabs);
        ui.set_auto_reload(prefs.auto_reload);
        ui.set_inverted(prefs.inverted);
        if let Some(dark) = prefs.dark {
            ui.set_dark_mode(dark);
        }
    }

    pub(super) fn save_preferences(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let mut prefs = self.prefs.borrow_mut();
        let window = ui.window();
        if !window.is_fullscreen()
            && !window.is_maximized()
            && !window.is_minimized()
            && !ui.get_presenting()
        {
            let size = window.size().to_logical(window.scale_factor());
            if size.width >= 640. && size.height >= 360. {
                prefs.window_size = Some((size.width, size.height));
            }
        }
        prefs.auto_reload = ui.get_auto_reload();
        prefs.restore_tabs = ui.get_restore_tabs();
        prefs.inverted = ui.get_inverted();
        prefs.save_tabs(&self.tabs.borrow(), self.active.get());
        if prefs.write().is_err() {
            self.toast("Ne mogu da sačuvam podešavanja");
        }
    }

    pub(super) fn toggle_theme(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let dark = !ui.get_dark_mode();
            ui.set_dark_mode(dark);
            self.prefs.borrow_mut().dark = Some(dark);
            self.save_preferences();
        }
    }

    pub(super) fn restore_tabs(&self) {
        let (tabs, index) = self.prefs.borrow().startup();
        let Some(path) = tabs.get(index).cloned() else {
            return;
        };
        *self.tabs.borrow_mut() = tabs;
        self.active.set(index);
        self.sync_tabs();
        self.open(path);
    }

    pub(super) fn refresh_marks(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let prefs = self.prefs.borrow();
        let path = self.cur_path.borrow();
        let marks = path
            .as_ref()
            .and_then(|p| prefs.bookmarks.get(p))
            .into_iter()
            .flatten()
            .filter(|&&p| p < ui.get_page_count() as usize)
            .map(|&p| p as i32)
            .collect::<Vec<_>>();
        ui.set_marks(ModelRc::from(Rc::new(VecModel::from(marks))));
    }

    pub(super) fn bookmark(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        if !ui.get_has_doc() {
            return;
        }
        let Some(path) = self.cur_path.borrow().clone() else {
            return;
        };
        let page = self.v.borrow().current;
        let added = self.prefs.borrow_mut().toggle(path, page);
        self.refresh_marks();
        self.toast(if added {
            "Obeleživač dodat"
        } else {
            "Obeleživač uklonjen"
        });
        self.save_preferences();
    }

    pub(super) fn check_file(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        if self.editor.busy()
            || ui.get_dirty()
            || ui.get_presenting()
            || !ui.get_auto_reload()
            || !ui.get_has_doc()
            || ui.get_print_open()
            || ui.get_dialog() != 0
        {
            return;
        }
        let Some(path) = self.cur_path.borrow().clone() else {
            return;
        };
        if self.watch.borrow_mut().changed(stamp(&path)) {
            let rot = self.v.borrow().rot;
            self.open(path);
            self.reload
                .set(Some((rot, ui.get_sidebar_visible(), ui.get_show_thumbs())));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_size_roundtrip_and_legacy_settings() {
        let mut prefs: Preferences = serde_json::from_str("{}").unwrap();
        assert!(prefs.normal_size().is_none());
        prefs.window_size = Some((1200., 800.));
        let saved: Preferences =
            serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
        assert_eq!(
            saved.normal_size(),
            Some(slint::LogicalSize::new(1200., 800.))
        );
        prefs.window_size = Some((1., 0.));
        assert!(prefs.normal_size().is_none());
    }
    #[test]
    fn bookmarks_roundtrip_and_toggle() {
        let mut p = Preferences::default();
        let path = PathBuf::from("Čitanje / PDF.pdf");
        assert!(p.toggle(path.clone(), 7));
        assert!(p.toggle(path.clone(), 1));
        let mut p: Preferences = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(
            p.bookmarks[&path].iter().copied().collect::<Vec<_>>(),
            [1, 7]
        );
        assert!(!p.toggle(path.clone(), 7));
        assert!(!p.toggle(path, 1));
        assert!(p.bookmarks.is_empty());
    }
    #[test]
    fn restore_skips_missing_and_keeps_active() {
        let mut p = Preferences {
            restore_tabs: true,
            ..Default::default()
        };
        let files = vec![
            "missing-test.pdf".into(),
            PathBuf::from("tests/fixtures/reading.pdf"),
        ];
        p.save_tabs(&files, 1);
        assert_eq!(p.startup(), (vec![files[1].clone()], 0));
        p.restore_tabs = false;
        p.save_tabs(&files, 1);
        assert!(p.tabs.is_empty() && p.active.is_none());
    }
    #[test]
    fn reload_waits_for_stable_file() {
        let mut w = Watch::default();
        let state = |n| Some((SystemTime::UNIX_EPOCH, n));
        for size in [0, 0, 100, 200] {
            assert!(!w.changed(state(size)));
        }
        assert!(w.changed(state(200)));
        assert!(!w.changed(state(200)));
        assert!(!w.changed(None));
    }
}
