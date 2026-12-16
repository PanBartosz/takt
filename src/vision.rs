//! Screen-only fallback. Inspired by Neru's segment/compact detectors
//! (see LICENSE-Neru). Pixel edges -> run-length connected components ->
//! frames, pictures, glyph runs -> whole UI labels. No OCR or network.
use crate::desktop::Rect;
use anyhow::{Context, Result, ensure};
use std::cmp::{max, min};
use std::time::Instant;

#[derive(Clone, Copy)]
pub struct Image<'a> {
    pub pixels: &'a [u8],
    pub stride: usize,
    pub width: usize,
    pub height: usize,
}
impl<'a> Image<'a> {
    fn row(&self, y: usize) -> &'a [u8] {
        let a = self.stride * y;
        &self.pixels[a..a + self.width * 4]
    }
    pub fn crop(&self, area: Rect) -> Option<Self> {
        let r = area.clip(Rect::new(0, 0, self.width as i32, self.height as i32))?;
        Some(Self {
            pixels: &self.pixels[r.y as usize * self.stride + r.x as usize * 4..],
            width: r.w as usize,
            height: r.h as usize,
            stride: self.stride,
        })
    }
    fn at(&self, x: i32, y: i32) -> [u8; 3] {
        let i = x.clamp(0, self.width as i32 - 1) as usize * 4;
        let r = self.row(y.clamp(0, self.height as i32 - 1) as usize);
        [r[i], r[i + 1], r[i + 2]]
    }
}
fn diff(a: [u8; 3], b: [u8; 3]) -> u8 {
    max(
        a[0].abs_diff(b[0]),
        max(a[1].abs_diff(b[1]), a[2].abs_diff(b[2])),
    )
}
const STEP: u8 = 10;

// Pack 64 horizontal pixels into a word. Flat regions skip the component
// classifier in a single branch. Each channel is compared independently.
fn mask(row: &[u8], above: &[u8], start: usize, n: usize, step: u8) -> u64 {
    let mut bits = 0_u64;
    let mut offset = 0;
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::*;
        let len = n & !3;
        assert!(start > 0 && n <= 64 && (start + len) * 4 <= row.len() && row.len() == above.len());
        // SAFETY: SSE2 is a baseline x86_64 feature. Each unaligned load spans
        // exactly four BGRA pixels in the validated slice, including x-1.
        unsafe {
            let thresh = _mm_set1_epi8((step - 1) as i8);
            let dist = |a, b| _mm_or_si128(_mm_subs_epu8(a, b), _mm_subs_epu8(b, a));
            while offset < len {
                let x = (start + offset) * 4;
                let a = _mm_loadu_si128(row.as_ptr().add(x).cast());
                let l = _mm_loadu_si128(row.as_ptr().add(x - 4).cast());
                let t = _mm_loadu_si128(above.as_ptr().add(x).cast());
                let d = _mm_max_epu8(dist(a, l), dist(a, t));
                let ink = _mm_and_si128(_mm_subs_epu8(d, thresh), _mm_set1_epi32(0xffffff));
                let no = _mm_cmpeq_epi32(ink, _mm_setzero_si128());
                bits |= ((_mm_movemask_ps(_mm_castsi128_ps(no)) ^ 15) as u64) << offset;
                offset += 4;
            }
        }
    }
    for k in offset..n {
        let a = (start + k) * 4;
        if (a..a + 3)
            .any(|x| row[x].abs_diff(row[x - 4]) >= step || row[x].abs_diff(above[x]) >= step)
        {
            bits |= 1 << k
        }
    }
    bits
}
#[derive(Clone, Copy)]
struct Blob {
    r: Rect,
    mass: i32,
    strongest: i32,
    head: i32,
    foot: i32,
}
impl Blob {
    fn run(x: i32, y: i32, w: i32) -> Self {
        Self {
            r: Rect::new(x, y, w, 1),
            mass: w,
            strongest: w,
            head: w,
            foot: w,
        }
    }
    fn add(&mut self, other: Self) {
        let (a, b) = (self.r, other.r);
        if b.y < a.y {
            self.head = other.head
        } else if b.y <= a.y + 2 {
            self.head = max(self.head, other.head)
        }
        if b.bottom() > a.bottom() + 2 {
            self.foot = other.foot
        } else if b.bottom() >= a.bottom() - 2 {
            self.foot = max(self.foot, other.foot)
        }
        self.strongest = max(self.strongest, other.strongest);
        self.r = union(a, b);
        self.mass += other.mass;
    }
}
fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (min(a.x, b.x), min(a.y, b.y));
    Rect::new(
        x,
        y,
        max(a.right(), b.right()) - x,
        max(a.bottom(), b.bottom()) - y,
    )
}
#[derive(Default)]
struct Components {
    b: Vec<Blob>,
    parent: Vec<usize>,
}
impl Components {
    fn root(&mut self, mut i: usize) -> usize {
        while self.parent[i] != i {
            self.parent[i] = self.parent[self.parent[i]];
            i = self.parent[i]
        }
        i
    }
    fn append(&mut self, run: Blob, above: &[(i32, i32, usize)], pos: &mut usize) -> usize {
        let end = run.r.right();
        while *pos < above.len() && above[*pos].1 < run.r.x {
            *pos += 1
        }
        let mut found = None;
        for &(left, _, id) in &above[*pos..] {
            if left > end {
                break;
            }
            let j = self.root(id);
            if let Some(i) = found {
                if i != j {
                    let b = self.b[j];
                    self.parent[j] = i;
                    self.b[i].add(b)
                }
            } else {
                found = Some(j);
                self.b[j].add(run)
            }
        }
        found.unwrap_or_else(|| {
            let i = self.b.len();
            self.parent.push(i);
            self.b.push(run);
            i
        })
    }
}
fn blobs(img: Image) -> Vec<Blob> {
    let mut data = Components::default();
    let (mut prev, mut curr) = (Vec::new(), Vec::new());
    let cols = img.width.div_ceil(64);
    let mut words = vec![0u64; cols * img.height];
    let mut dense = vec![0u16; cols * img.height.div_ceil(32)];
    for y in 1..img.height {
        let row = img.row(y);
        let above = img.row(y - 1);
        for x in 0..cols {
            let off = x * 64 + 1;
            let n = min(img.width - off, 64);
            let bits = mask(row, above, off, n, STEP);
            words[y * cols + x] = bits;
            dense[y / 32 * cols + x] += bits.count_ones() as u16;
        }
    }
    for y in 1..img.height {
        let mut pos = 0;
        curr.clear();
        let mut x0 = None;
        for x in 0..cols {
            let off = x * 64 + 1;
            let mut b = words[y * cols + x];
            // Textured video and photographs get a second pass. Retain the
            // silhouette as a single component instead of labelling every speck.
            let density = dense[y / 32 * cols + x];
            if density > 1300 {
                let n = min(img.width - off, 64);
                let muted = mask(img.row(y), img.row(y - 1), off, n, 65);
                if density > 1620 || muted.count_ones() > 19 {
                    b = if n == 64 { u64::MAX } else { (1u64 << n) - 1 }
                } else {
                    b = muted
                }
            }
            let mut k = 0;
            while k < 64 && (b != 0 || x0.is_some()) {
                if let Some(start) = x0 {
                    let l = b.trailing_ones() as usize;
                    k += l;
                    if k >= 64 {
                        break;
                    }
                    let run = Blob::run(start as i32, y as i32, (off + k - start) as i32);
                    let id = data.append(run, &prev, &mut pos);
                    curr.push((run.r.x, run.r.right(), id));
                    x0 = None;
                    b >>= l;
                } else if b != 0 {
                    let l = b.trailing_zeros() as usize;
                    k += l;
                    b >>= l;
                    x0 = Some(off + k)
                }
            }
        }
        if let Some(start) = x0 {
            let run = Blob::run(start as i32, y as i32, (img.width - start) as i32);
            let id = data.append(run, &prev, &mut pos);
            curr.push((run.r.x, run.r.right(), id))
        }
        std::mem::swap(&mut curr, &mut prev);
        if data.b.len() > 150_000 {
            break;
        }
    }
    data.b
        .into_iter()
        .enumerate()
        .filter_map(|(i, b)| (data.parent[i] == i && b.mass >= 4).then_some(b))
        .collect()
}

#[derive(Clone, Copy, Debug)]
struct Glyph {
    r: Rect,
    bg: [u8; 3],
    ink: [u8; 3],
    parts: u32,
}
fn glyph(img: Image, b: Blob) -> Glyph {
    let r = b.r;
    let bg = img.at(r.x - 1, r.y - 1);
    let mut ink = bg;
    for y in [r.y + r.h / 3, r.center().1, r.bottom() - r.h / 4 - 1] {
        for x in (r.x..r.right()).step_by((r.w as usize / 18).max(1)) {
            let c = img.at(x, y);
            if diff(c, bg) > diff(ink, bg) {
                ink = c
            }
        }
    }
    Glyph {
        r,
        bg,
        ink,
        parts: 1,
    }
}
fn join(a: &Glyph, b: &Glyph, scale: f64, words: bool) -> bool {
    let (u, v) = (a.r, b.r);
    let (h, l) = (max(u.h, v.h), min(u.h, v.h));
    let gap = v.x - u.right();
    let overlap = min(u.bottom(), v.bottom()) - max(u.y, v.y);
    if gap < -min(u.w, v.w) - 2
        || gap > max((3. * scale) as i32, h)
        || overlap * 3 < l * 2
        || (u.center().1 - v.center().1).abs() * 3 > h
    {
        return false;
    }
    if gap > 0
        && diff(a.ink, b.ink) > 72
        && diff(a.bg, b.bg) < 35
        && (a.parts > 1 || u.w >= u.h)
        && v.h * 3 > h * 2
        && gap * 7 > h
    {
        return false;
    }
    if gap <= (scale * 2.).ceil() as i32 && (l * 2 >= h || gap < 0) {
        return true;
    }
    if diff(a.bg, b.bg) > 49 || diff(a.ink, b.ink) > 72 && gap * 10 > h * 2 || l * 2 < h {
        return false;
    }
    // A tall separated bar between navigation items is a delimiter.
    if words && gap > (scale * 3.).round() as i32 && min(u.w, v.w) * 3 < l {
        return false;
    }
    if words && gap * 6 > h && diff(a.ink, b.ink) > 53 && u.w > h && v.w > h {
        return false;
    }
    if !words {
        return gap * 10 <= h * 4;
    }
    // A complete monospaced word gap can be as wide as a lower-case glyph.
    // Require a word on at least one side before spanning that much space.
    // A compact secondary line often contains several independent actions
    // and tiny icon buttons. Keep the word-sized groups from the first pass.
    if (h <= (scale * 12.).round() as i32 && (min(u.w, v.w) < h * 2 || min(u.w, v.w) > h * 4))
        || (a.parts == 1 && b.parts == 1 && u.w * 3 < h * 4 && v.w * 3 < h * 4)
    {
        return gap * 10 <= h * 4;
    }
    let reach = if a.parts >= 2 || b.parts >= 2 { 67 } else { 54 };
    gap * 100 <= h * reach && (u.w > h || v.w > h || gap * 10 <= h * 4)
}
fn merge(mut list: Vec<Glyph>, scale: f64, phrases: bool) -> Vec<Glyph> {
    list.sort_unstable_by_key(|g| g.r.x);
    // Bins by row keep neighbouring searches local on dense terminals.
    let step = (scale * 11.).ceil() as i32;
    let mut bins = vec![
        Vec::<usize>::new();
        list.iter()
            .map(|g| g.r.bottom() / step)
            .max()
            .unwrap_or_default() as usize
            + 4
    ];
    let mut out: Vec<Glyph> = Vec::new();
    for b in list {
        let row = (b.r.center().1 / step) as usize;
        let mut choice = None;
        for bin in &mut bins[row.saturating_sub(2)..=row + 2] {
            bin.retain(|&id| out[id].r.right() + step * 5 >= b.r.x);
            for &i in bin.iter() {
                if join(&out[i], &b, scale, phrases) {
                    let a = out[i].r;
                    let penalty =
                        (a.center().1 - b.r.center().1).abs() * 3 + (b.r.x - a.right()).abs();
                    if choice.is_none_or(|(p, _)| p > penalty) {
                        choice = Some((penalty, i))
                    }
                }
            }
        }
        if let Some((_, i)) = choice {
            let a = &mut out[i];
            a.parts += b.parts;
            if b.r.area() > a.r.area() {
                a.bg = b.bg;
                a.ink = b.ink
            }
            a.r = union(a.r, b.r);
        } else {
            bins[row].push(out.len());
            out.push(b);
        }
    }
    out
}

// Fixed-width terminals have gaps of one or more WHOLE cells between
// words. Learn the grid from repeated left and right edges in this frame.
// Do not widen the spacing rule for adjacent buttons or proportional menus.
fn terminal_rows(mut labels: Vec<Glyph>, scale: f64) -> Vec<Glyph> {
    if labels.len() < 16 {
        return labels;
    }
    let mut best = None;
    let mut top = 0;
    for pitch in ((5.5 * scale).round() as i32).max(5)..=(17. * scale).ceil() as i32 {
        let mut hist = vec![0; pitch as usize];
        let mut total = 0;
        for g in &labels {
            let r = g.r;
            if r.h * 5 < pitch * 4 || r.h > pitch * 2 || r.w < pitch * 2 {
                continue;
            }
            total += 1;
            let bearing = (r.w + 2).rem_euclid(pitch);
            if bearing.min(pitch - bearing) > 2 {
                continue;
            }
            let x = (r.x - 1).rem_euclid(pitch);
            hist[x as usize] += 1;
        }
        let (phase, count) = hist.iter().enumerate().max_by_key(|(_, n)| *n).unwrap();
        // Sparse menu rows with repeated columns can mimic a terminal grid.
        // Require independent evidence from the frame, including short tokens.
        if *count >= 9 && *count * 5 >= total && *count * 10 >= labels.len() && *count > top {
            best = Some((pitch, phase as i32));
            top = *count;
        }
    }
    let Some((pitch, phase)) = best else {
        return labels;
    };
    let aligned = |r: Rect| {
        let dx = (r.x - 1 - phase).rem_euclid(pitch);
        dx.min(pitch - dx) <= 2 && r.h * 2 >= pitch && r.h <= pitch * 2
    };
    labels.sort_by_key(|g| g.r.x);
    let mut result: Vec<Glyph> = vec![];
    let mut by_row: Vec<Vec<usize>> = vec![
        vec![];
        labels
            .iter()
            .map(|g| g.r.bottom() / pitch)
            .max()
            .unwrap_or(0) as usize
            + 2
    ];
    for g in labels {
        if !aligned(g.r) {
            result.push(g);
            continue;
        }
        let row = (g.r.center().1 / pitch) as usize;
        let mut peer = None;
        for bin in &by_row[row.saturating_sub(1)..=row + 1] {
            for &i in bin.iter().rev() {
                let a = result[i].r;
                if g.r.x - a.right() > 3 * pitch + 2 {
                    continue;
                }
                if (a.center().1 - g.r.center().1).abs() <= pitch / 2
                    && g.r.x >= a.right() - 2
                    && a.w.max(g.r.w) >= pitch * 2 - 3
                    && diff(result[i].bg, g.bg) < 52
                {
                    peer = Some(i);
                    break;
                }
            }
        }
        if let Some(i) = peer {
            result[i].r = union(result[i].r, g.r);
            result[i].parts += g.parts;
        } else {
            by_row[row].push(result.len());
            result.push(g)
        }
    }
    result
}

// A row of glyphs can have a continuous baseline. A real outline must
// have sustained edges on the other three sides too. Checking the actual
// pixels avoids classifying the counters of a large heading as controls.
fn outline(img: Image, r: Rect, scale: f64) -> bool {
    let pad = (scale * 1.6).round().clamp(1., 5.) as i32;
    let side = |x: i32, y: i32, dx: i32, dy: i32| {
        let c = img.at(x - dx, y - dy);
        (0..pad).any(|n| diff(c, img.at(x + n * dx, y + n * dy)) >= STEP)
    };
    let mut score = [0; 4];
    for k in 2..=8 {
        let x = r.x + r.w * k / 10;
        let y = r.y + r.h * k / 10;
        score[0] += side(x, r.y, 0, 1) as i32;
        score[1] += side(x, r.bottom() - 1, 0, -1) as i32;
        score[2] += side(r.x, y, 1, 0) as i32;
        score[3] += side(r.right() - 1, y, -1, 0) as i32;
    }
    score.iter().all(|n| *n >= 5)
    // The straight portions of pill-shaped controls end at the
    // horizontal tangent. Their side edges converge at mid-height.
    || (r.w*2 >= r.h*5 && r.h >= (14.*scale) as i32 &&
        score[0]>=5 && score[1]>=5 && score[2]>=3 && score[3]>=3)
}

pub fn detect(img: Image, scale: f64, mode: &str) -> Vec<Rect> {
    if img.width < 4 || img.height < 4 {
        return vec![];
    }
    let px = |v: f64| (scale * v).round().max(1.) as i32;
    let mut components = blobs(img);
    components.sort_unstable_by_key(|b| std::cmp::Reverse(b.r.area()));
    let tracks: Vec<_> = components
        .iter()
        .map(|b| b.r)
        .filter(|r| r.w >= px(185.) && r.h >= px(2.) && r.h <= px(13.) && r.w > r.h * 30)
        .collect();
    let mut players = vec![];
    let mut frames = vec![];
    let mut letters = vec![];
    let mut media = vec![];
    for b in components {
        let r = b.r;
        if min(r.w, r.h) <= px(1.) && max(r.w, r.h) > px(14.) {
            continue;
        }
        if r.w < 2 || r.h < 2 || r.area() < px(2.) as i64 * 4 {
            continue;
        }
        let full = b.strongest * 10 > r.w * 6;
        let frame = full
            && max(b.head, b.foot) * 10 > r.w * 5
            && r.w >= px(11.)
            && r.h >= px(9.)
            && outline(img, r, scale);
        let dense = b.mass as i64 * 10 > r.area() * 4;
        if r.h > px(63.) || r.w > px(330.) {
            if dense && min(r.w, r.h) > px(34.) && r.w < r.h * 4 && r.h < r.w * 4 {
                media.push(r);
                if r.w <= px(500.) && r.h <= px(356.) {
                    frames.push(r)
                }
            } else if full
                && max(b.head, b.foot) * 10 > r.w * 5
                && r.w * 3 > r.h * 4
                && r.w < r.h * 3
                && r.w > px(280.)
                && r.h > px(140.)
                && tracks.iter().any(|q: &Rect| {
                    q.w * 5 > r.w * 4
                        && q.w < r.w - px(4.)
                        && (r.center().0 - q.center().0).abs() < r.w / 14
                        && q.h < px(12.)
                        && r.has(q.center())
                        && q.y > r.bottom() - r.h / 6
                })
            {
                players.push(r);
                media.push(Rect {
                    h: r.h - px(48.),
                    ..r
                });
            }
            continue;
        }
        if frames.len() > 2400 || letters.len() > 27000 {
            break;
        }
        if r.h <= px(2.) && r.w >= px(10.) {
            continue;
        }
        if frame
            && (r.w > r.h * 2 || r.h >= px(16.) || b.mass as i64 * 3 < r.area())
            && r.w >= px(13.)
        {
            frames.push(r);
            continue;
        }
        if r.h < px(3.) || r.w > r.h * 12 && r.h < px(7.) {
            continue;
        }
        letters.push(glyph(img, b))
    }
    // A hollow glyph can have four edges too. Use baseline neighbours to
    // disambiguate; detached toolbar buttons keep their own click areas.
    let mut bins = vec![Vec::<Rect>::new(); img.height / 16 + 1];
    for g in &letters {
        bins[g.r.center().1 as usize / 16].push(g.r)
    }
    frames.retain(|&r| {
        if r.h > px(43.) || r.w > r.h * 2 {
            return true;
        }
        let row = r.center().1 as usize / 16;
        let delta = min(r.h / 5, px(4.));
        let peer = bins[row.saturating_sub(1)..=(row + 1).min(bins.len() - 1)]
            .iter()
            .flatten()
            .any(|q| {
                let gap = max(r.x, q.x) - min(r.right(), q.right());
                gap >= -delta
                    && gap <= delta
                    && min(q.h, r.h) * 2 >= max(q.h, r.h)
                    && (q.center().1 - r.center().1).abs() <= delta + 2
            });
        if peer {
            letters.push(glyph(
                img,
                Blob {
                    r,
                    mass: 0,
                    strongest: 0,
                    head: 0,
                    foot: 0,
                },
            ))
        }
        !peer
    });
    let mut out: Vec<Rect> = vec![];
    let mut emit = |r: Rect| {
        if out.len() >= 1600 {
            return;
        }
        if !out.iter().any(|q| {
            q.has(r.center())
                || q.clip(r)
                    .is_some_and(|p| p.area() * 4 >= q.area().min(r.area()) * 3)
        }) {
            out.push(r)
        }
    };
    for r in players {
        let (x, y) = r.center();
        emit(Rect::new(x - px(24.), y - px(22.), px(48.), px(44.)));
        for &t in &tracks {
            if r.has(t.center()) && t.y > r.bottom() - r.h / 6 {
                emit(t)
            }
        }
    }
    for r in frames {
        if !media.iter().any(|m| *m != r && m.has(r.center())) {
            emit(r)
        }
    }
    let words = merge(letters, scale, false);
    let mut rows = if mode == "words" {
        words
    } else {
        terminal_rows(merge(words, scale, true), scale)
    };
    rows.sort_unstable_by_key(|g| std::cmp::Reverse(g.r.area()));
    for g in rows {
        let r = g.r;
        if r.h < px(5.)
            || r.w < px(4.)
            || r.w > px(860.)
            || r.h > px(65.)
            || r.area() < (px(6.) * px(6.)) as i64
        {
            continue;
        }
        if g.parts == 1 && r.w < px(7.) && r.h < px(10.) {
            continue;
        }
        if mode == "controls" && (r.h < px(11.) || g.parts > 3 || r.w > r.h * 3) {
            continue;
        }
        if media.iter().any(|m| m.has(r.center())) {
            continue;
        }
        emit(r)
    }
    out.into_iter().map(|r| r.scaled(1. / scale)).collect()
}
pub fn bench(path: &str, scale: f64, mode: &str) -> Result<()> {
    ensure!(
        scale.is_finite() && (0.5..=8.).contains(&scale),
        "scale must be between 0.5 and 8"
    );
    ensure!(
        matches!(mode, "compact" | "words" | "controls"),
        "invalid detector"
    );
    let mut dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path)?));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info()?;
    let mut b = vec![0; reader.output_buffer_size().context("png size")?];
    let info = reader.next_frame(&mut b)?;
    let ch = info.color_type.samples();
    ensure!(ch == 3 || ch == 4, "RGB or RGBA required");
    let data: Vec<_> = b[..info.buffer_size()]
        .chunks_exact(ch)
        .flat_map(|p| [p[0], p[1], p[2], 255])
        .collect();
    let img = Image {
        pixels: &data,
        stride: info.width as usize * 4,
        width: info.width as usize,
        height: info.height as usize,
    };
    let mut times = vec![];
    let mut items = vec![];
    for _ in 0..11 {
        let now = Instant::now();
        items = detect(img, scale, mode);
        times.push(now.elapsed().as_micros())
    }
    times.sort();
    println!(
        "{}",
        serde_json::json!({"us":times[5],"rects":items.iter().map(|r|[r.x,r.y,r.w,r.h]).collect::<Vec<_>>()})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges_equal_scalar_for_every_tail_and_ignore_alpha() {
        let mut row = vec![48u8; 78 * 4];
        let mut above = row.clone();
        for x in 0..78 {
            row[4 * x + 3] = 255;
            row[4 * x + x % 3] += ((x * 59) % 19) as u8;
            above[4 * x + (x + 1) % 3] += ((x * 3) % 17) as u8;
        }
        for start in 1..=13 {
            for n in 0..=64 {
                let mut expected = 0u64;
                for k in 0..n {
                    let i = 4 * (start + k);
                    for j in i..i + 3 {
                        if row[j].abs_diff(row[j - 4]) >= STEP || row[j].abs_diff(above[j]) >= STEP
                        {
                            expected |= 1 << k;
                        }
                    }
                }
                assert_eq!(mask(&row, &above, start, n, STEP), expected);
            }
        }
    }

    #[test]
    fn strided_crop_preserves_rectangle_across_mask_boundaries() {
        let stride = 344 * 4;
        let mut buf = vec![0; stride * 92];
        for y in 31..67 {
            buf[y * stride + 48 * 4..y * stride + 248 * 4].fill(240);
        }
        let img = Image {
            pixels: &buf,
            stride,
            width: 330,
            height: 92,
        };
        let crop = img.crop(Rect::new(13, 10, 300, 75)).unwrap();
        assert_eq!(blobs(crop).len(), 1);
        assert!(detect(crop, 1., "compact").iter().any(|r| r.has((135, 38))));
        assert!(img.crop(Rect::new(344, 0, 20, 20)).is_none());
        for width in [1, 2, 63, 64, 65, 66, 128, 129] {
            let square = img.crop(Rect::new(0, 0, width, 20)).unwrap();
            assert!(blobs(square).is_empty());
        }
    }

    #[test]
    fn terminal_groups_words_but_separates_columns() {
        let mut words = vec![];
        for line in 0..10 {
            for x in [9, 49, 89, 321] {
                words.push(Glyph {
                    r: Rect::new(x, 10 + line * 21, 30, 13),
                    bg: [11; 3],
                    ink: [223; 3],
                    parts: 4,
                });
            }
        }
        let lines = terminal_rows(words, 1.);
        assert_eq!(lines.len(), 20);
        assert!(lines.iter().any(|g| g.r == Rect::new(9, 10, 110, 13)));
    }
}

#[cfg(test)]
mod shapes {
    use super::*;
    #[test]
    fn neighbouring_pills_are_distinct_controls() {
        let mut pixels = vec![255; 4 * 380 * 90];
        for y in 10_i32..52 {
            for x in 1_i32..380 {
                if [17, 170].iter().any(|a| {
                    let dx = x - x.clamp(a + 21, a + 129);
                    dx * dx + (y - 31) * (y - 31) <= 21 * 21
                }) {
                    let i = 4 * (y * 380 + x) as usize;
                    pixels[i..i + 3].copy_from_slice(&[209, 237, 255]);
                }
            }
        }
        let img = Image {
            pixels: &pixels,
            stride: 380 * 4,
            width: 380,
            height: 90,
        };
        let buttons = detect(img, 5. / 3., "compact");
        assert_eq!(buttons.len(), 2, "{buttons:?}");
        assert!(buttons.iter().any(|r| r.has((54, 18))));
        assert!(buttons.iter().any(|r| r.has((145, 18))));
    }
}
