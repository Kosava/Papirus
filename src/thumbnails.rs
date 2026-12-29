use super::*;

pub(super) fn thumb_range(offset: f32, height: f32, count: usize) -> std::ops::Range<usize> {
    let first = (offset / 164.).floor() as usize;
    let end = ((offset + height) / 164.).ceil() as usize;
    first.saturating_sub(1).min(count)..end.saturating_add(1).min(count)
}

impl App {
    pub(super) fn thumbnails(&self, offset: f32, height: f32) {
        let count = self.thumbs.row_count();
        let next = thumb_range(offset, height, count);
        let mut old = self.thumb_range.borrow_mut();
        if next == *old {
            return;
        }
        for i in old.clone().filter(|i| !next.contains(i)) {
            self.thumbs.set_row_data(i, Image::default());
        }
        self.shared.thumb_lo.store(next.start, Relaxed);
        self.shared.thumb_end.store(next.end, Relaxed);
        let doc = self.shared.doc.load(Relaxed);
        for page in next.clone().filter(|i| !old.contains(i)) {
            let _ = self.tx.send(Cmd::Thumbnail { page, doc });
        }
        *old = next;
    }
    pub(super) fn reset_thumbnails(&self, n: usize) {
        self.shared.thumb_end.store(0, Relaxed);
        *self.thumb_range.borrow_mut() = 0..0;
        self.thumbs.set_vec(vec![Image::default(); n]);
    }
    pub(super) fn on_thumbnail(&self, doc: u64, page: usize, buf: SharedPixelBuffer<Rgba8Pixel>) {
        if doc == self.shared.doc.load(Relaxed) && self.thumb_range.borrow().contains(&page) {
            self.thumbs.set_row_data(page, Image::from_rgba8(buf));
        }
    }
}
#[test]
fn thumbnail_window_is_bounded() {
    assert_eq!(thumb_range(0., 328., 10000), 0..3);
    assert_eq!(thumb_range(1640., 328., 10000), 9..13);
    assert_eq!(thumb_range(1640., 328., 11), 9..11);
    assert_eq!(thumb_range(0., 800., 0), 0..0);
}
