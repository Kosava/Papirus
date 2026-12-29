use super::*;

#[derive(Clone, Copy)]
pub(super) struct Slide {
    page: usize,
    fullscreen: bool,
}

fn destination(page: usize, count: usize, action: &str) -> usize {
    match action {
        "slide-first" => 0,
        "slide-last" => count - 1,
        "slide-next" => (page + 1).min(count - 1),
        "slide-prev" => page.saturating_sub(1),
        _ => page,
    }
}

impl App {
    pub(super) fn present(&self, action: &str) {
        let Some(ui) = self.ui.upgrade() else { return };
        let v = self.v.borrow();
        if v.sizes.is_empty() || !ui.get_has_doc() {
            return;
        }
        let mut slide = self.slide.get().unwrap_or_else(|| Slide {
            page: v.current,
            fullscreen: ui.window().is_fullscreen(),
        });
        let page = destination(slide.page, v.sizes.len(), action);
        if self.slide.get().is_some() && page == slide.page {
            return;
        }
        slide.page = page;
        self.slide.set(Some(slide));
        let rot = v.rot;
        let (w, h) = v.sizes[page];
        drop(v);
        ui.set_presenting(true);
        ui.set_slide_number(page as i32 + 1);
        ui.window().set_fullscreen(true);
        let width = (2160. * w / h.max(1.)).clamp(1., MAX_TEX) as u32;
        let id = self.shared.slide.fetch_add(1, Relaxed) + 1;
        let _ = self.tx.send(Cmd::Slide {
            page,
            width,
            rot,
            id,
            inverted: ui.get_inverted(),
        });
    }
    pub(super) fn slide_ready(&self, id: u64, image: Option<SharedPixelBuffer<Rgba8Pixel>>) {
        if id != self.shared.slide.load(Relaxed) {
            return;
        }
        let Some(ui) = self.ui.upgrade() else { return };
        if let Some(buf) = image {
            ui.set_slide_image(Image::from_rgba8(buf));
        } else {
            self.end_show();
            self.toast("Ne mogu da prikažem stranu");
        }
    }
    pub(super) fn end_show(&self) {
        let Some(slide) = self.slide.take() else {
            return;
        };
        self.shared.slide.fetch_add(1, Relaxed);
        if let Some(ui) = self.ui.upgrade() {
            ui.set_presenting(false);
            ui.set_slide_image(Image::default());
            ui.window().set_fullscreen(slide.fullscreen);
            self.goto_page(slide.page);
        }
    }
}

#[test]
fn slide_navigation_stops_at_bounds() {
    assert_eq!(destination(0, 10, "slide-prev"), 0);
    assert_eq!(destination(9, 10, "slide-next"), 9);
    assert_eq!(destination(4, 10, "slide-last"), 9);
    assert_eq!(destination(4, 10, "slide-first"), 0);
    assert_eq!(destination(2, 10, "slide-next"), 3);
}
