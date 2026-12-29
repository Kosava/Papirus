use super::*;

/// Rotiraj RGBA sliku za `rot` × 90° udesno.
fn rotate_rgba(src: &[u8], w: usize, h: usize, rot: u8) -> (Vec<u8>, usize, usize) {
    let rot = rot % 4;
    if rot == 0 {
        return (src.to_vec(), w, h);
    }
    let (nw, nh) = if rot % 2 == 1 { (h, w) } else { (w, h) };
    let mut out = vec![0u8; nw * nh * 4];
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = match rot {
                1 => (h - 1 - y, x),
                2 => (w - 1 - x, h - 1 - y),
                _ => (y, w - 1 - x),
            };
            let si = (y * w + x) * 4;
            let di = (ny * nw + nx) * 4;
            out[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
    (out, nw, nh)
}

/// Renderuj stranu tako da prikazana (rotirana) širina bude `px_w` piksela.
pub(super) fn render_page(
    doc: &PdfDocument,
    page: usize,
    px_w: u32,
    rot: u8,
) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let page = doc.pages().get(page as PdfPageIndex).ok()?;
    // Strana se renderuje nerotirana (širina prilagođena rotaciji), pa se okreće ovde.
    let (rw, rh) = (page.width().value, page.height().value);
    let target = if rot % 2 == 1 {
        (px_w as f32 * rw / rh.max(1.0)).round().max(1.0) as u32
    } else {
        px_w
    };
    let bmp = page
        .render_with_config(
            &PdfRenderConfig::new()
                .set_target_width(target as Pixels)
                .render_form_data(true),
        )
        .ok()?;
    let (w, h) = (bmp.width() as usize, bmp.height() as usize);
    let rgba = bmp.as_rgba_bytes();
    if rgba.len() < w * h * 4 {
        return None;
    }
    if rot == 0 {
        return Some(SharedPixelBuffer::clone_from_slice(
            &rgba[..w * h * 4],
            w as u32,
            h as u32,
        ));
    }
    let (data, nw, nh) = rotate_rgba(&rgba[..w * h * 4], w, h, rot);
    Some(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &data, nw as u32, nh as u32,
    ))
}

// Samo prethodni opseg može sadržati slike i zahteve za renderovanje.
fn evicted_pages(
    retained: &mut std::ops::Range<usize>,
    next: std::ops::Range<usize>,
) -> impl Iterator<Item = usize> {
    let previous = std::mem::replace(retained, next.clone());
    previous.filter(move |page| !next.contains(page))
}

impl App {
    /// Poziva se na svaki skrol: određuje vidljive strane, traži njihove slike i linkove,
    /// izbacuje slike strana koje su daleko.
    pub(super) fn refresh(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let mut v = self.v.borrow_mut();
        let n = v.sizes.len();
        if n == 0 || v.tops.len() != n {
            return;
        }
        let top = -ui.get_scroll_y();
        let (first, last) = render_range(&v.tops, top, v.view_h);
        let lo = first.saturating_sub(2);
        let hi = (last + 2).min(n - 1);
        self.shared.lo.store(lo, Relaxed);
        self.shared.hi.store(hi, Relaxed);

        // trenutna strana
        let at_end = top + v.view_h >= v.content_h - 2.0;
        let cur = if at_end {
            row_first(&v.tops, n - 1)
        } else {
            row_first(&v.tops, page_at(&v.tops, top + v.view_h * 0.3))
        };
        if cur != v.current {
            v.current = cur;
        }
        ui.set_current_page(cur as i32);
        ui.set_page_text((cur + 1).to_string().into());

        // izbaci slike van opsega
        for i in evicted_pages(&mut v.retained, lo..hi + 1) {
            v.have[i] = 0;
            v.req[i] = 0;
            if let Some(mut it) = self.model.row_data(i) {
                it.image = Image::default();
                it.loaded = false;
                self.model.set_row_data(i, it);
            }
        }

        // zatraži vidljive, prvo najbliže
        let sf = ui.window().scale_factor();
        let gen = self.shared.gen.load(Relaxed);
        let doc = self.shared.doc.load(Relaxed);
        let mut idx: Vec<usize> = (first..=last).collect();
        idx.sort_by_key(|&i| i.abs_diff(cur));
        for i in idx {
            if v.links[i].is_none() && !v.links_req[i] {
                v.links_req[i] = true;
                let _ = self.tx.send(Cmd::Links { page: i, doc });
            }
            let px = (v.widths[i] * sf).round().clamp(16.0, MAX_TEX) as u32;
            if v.have[i] == px || v.req[i] == px {
                continue;
            }
            v.req[i] = px;
            let _ = self.tx.send(Cmd::Render {
                page: i,
                px_w: px,
                gen,
                rot: v.rot,
                inverted: ui.get_inverted(),
            });
        }
    }

    pub(super) fn on_rendered(
        &self,
        page: usize,
        px: u32,
        gen: u64,
        buf: SharedPixelBuffer<Rgba8Pixel>,
    ) {
        if gen != self.shared.gen.load(Relaxed) {
            return;
        }
        let mut v = self.v.borrow_mut();
        if page >= v.req.len() || v.req[page] != px {
            return; // u međuvremenu izbačena ili zamenjena
        }
        v.req[page] = 0;
        v.have[page] = px;
        if let Some(mut it) = self.model.row_data(page) {
            it.image = Image::from_rgba8(buf);
            it.loaded = true;
            self.model.set_row_data(page, it);
        }
    }

    pub(super) fn on_links(&self, doc: u64, page: usize, links: Vec<LinkInfo>) {
        if doc != self.shared.doc.load(Relaxed) {
            return;
        }
        let mut v = self.v.borrow_mut();
        if page < v.links.len() {
            v.links[page] = Some(links);
        }
    }
}

fn render_range(tops: &[f32], top: f32, height: f32) -> (usize, usize) {
    // Strane u istom redu dele koordinatu. Uvek zatraži obe.
    let first = row_first(tops, page_at(tops, top - height * 0.5));
    let last = page_at(tops, top + height * 1.5);
    (first, last)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn includes_left_page_after_jump() {
        assert_eq!(
            render_range(&[12., 12., 1012., 1012., 2012., 2012.], 1500., 800.),
            (2, 5)
        );
    }
    #[test]
    fn book_keeps_cover_separate() {
        assert_eq!(
            render_range(&[8., 1008., 1008., 2008.], 1450., 400.),
            (1, 3)
        );
    }
    #[test]
    fn single_page_end_is_bounded() {
        assert_eq!(render_range(&[8.], 500., 800.), (0, 0));
    }
    #[test]
    fn clockwise_rotation_preserves_pixels() {
        let data: Vec<u8> = (1..=6).flat_map(|x| [x, 0, 0, 255]).collect();
        let (rot, w, h) = rotate_rgba(&data, 3, 2, 1);
        assert_eq!((w, h), (2, 3));
        assert_eq!(
            rot.iter().step_by(4).copied().collect::<Vec<_>>(),
            [4, 1, 5, 2, 6, 3]
        );
        assert_eq!(rotate_rgba(&rot, w, h, 3), (data, 3, 2));
    }
}

#[test]
fn scroll_evicts_only_pages_leaving_window() {
    let mut range = 0..0;
    for (next, expected) in [
        (2..7, vec![]),
        (3..8, vec![2]),
        (1..6, vec![6, 7]),
        (9000..9005, vec![1, 2, 3, 4, 5]),
        (9000..9005, vec![]),
    ] {
        assert_eq!(
            evicted_pages(&mut range, next.clone()).collect::<Vec<_>>(),
            expected
        );
        assert_eq!(range, next);
    }
}

pub(super) fn invert_rgb(bytes: &mut [u8]) {
    for pixel in bytes.chunks_exact_mut(4) {
        for c in &mut pixel[..3] {
            *c = 255 - *c;
        }
    }
}
#[test]
fn night_reading_preserves_alpha() {
    let mut data = [0, 255, 32, 128];
    invert_rgb(&mut data);
    assert_eq!(data, [255, 0, 223, 128]);
    invert_rgb(&mut data);
    assert_eq!(data, [0, 255, 32, 128]);
}
