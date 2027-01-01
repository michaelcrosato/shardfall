//! A font made on the spot from pictures of letters: a browser draws the letters a page's own fonts
//! lack with the device's font (`pav_app::platform`), and this traces them into outlines egui can
//! set. So a page needs no Chinese, Japanese or Korean font of its own: megabytes every player
//! would load and few would see (the AI Hub's Languages v1 asks for it: "draw the characters your
//! font lacks with the device's own font").

/// How the letters were drawn: `em` pixels to the em, in cells of `width` x `height`, each letter's
/// origin `left` pixels in and `base` down.
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub em: f32,
    pub width: usize,
    pub height: usize,
    pub left: f32,
    pub base: f32,
}

/// A letter as it was drawn: how far it moves the pen (pixels), and its cover of the cell's pixels,
/// 0..255, row by row from the top.
pub struct Drawn {
    pub letter: char,
    pub advance: f32,
    pub cover: Vec<u8>,
}

/// Units to the em.
const UNITS: f32 = 1000.0;
/// How far (pixels) a traced line may leave the edge it follows.
const LOOSE: f32 = 0.22;

/// The letters as a TrueType font.
pub fn font(letters: &[Drawn], cell: Cell) -> Vec<u8> {
    let mut letters: Vec<&Drawn> = letters.iter().collect();
    letters.sort_by_key(|d| d.letter);
    letters.dedup_by_key(|d| d.letter);
    let unit = UNITS / cell.em;
    let (up, down) = (cell.base * unit, (cell.height as f32 - cell.base) * unit);
    // Glyph 0 is the one for letters there aren't: empty.
    let (mut glyf, mut loca, mut hmtx) = (Vec::new(), vec![0u32, 0], vec![0u8, 0, 0, 0]);
    hmtx[..2].copy_from_slice(&500u16.to_be_bytes());
    let (mut points, mut contours, mut widest) = (0u16, 0u16, 500u16);
    for d in &letters {
        let place = |(x, y): (f32, f32)| (((x - cell.left) * unit).round() as i16, ((cell.base - y) * unit).round() as i16);
        let outline: Vec<Vec<(i16, i16)>> =
            trace(&d.cover, cell.width, cell.height).into_iter().map(|c| c.into_iter().map(place).collect()).collect();
        let advance = (d.advance * unit).round().clamp(0.0, 4000.0) as u16;
        let left = outline.iter().flatten().map(|p| p.0).min().unwrap_or(0);
        hmtx.extend(advance.to_be_bytes());
        hmtx.extend(left.to_be_bytes());
        widest = widest.max(advance);
        points = points.max(outline.iter().map(|c| c.len() as u16).sum());
        contours = contours.max(outline.len() as u16);
        glyph(&mut glyf, &outline);
        loca.push(glyf.len() as u32);
    }
    let n = letters.len() as u16 + 1;
    let mut head = Vec::new();
    for v in [0x0001_0000u32, 0x0001_0000, 0, 0x5F0F_3CF5] {
        head.extend(v.to_be_bytes());
    }
    for v in [3u16, UNITS as u16] {
        head.extend(v.to_be_bytes());
    }
    head.extend([0u8; 16]);
    for v in [-1000i16, -(down as i16), 4000, up as i16, 0, 8, 2, 1, 0] {
        head.extend(v.to_be_bytes());
    }
    let mut hhea = 0x0001_0000u32.to_be_bytes().to_vec();
    for v in [up as i16, -(down as i16), 0, widest as i16, 0, 0, 4000, 1, 0, 0, 0, 0, 0, 0, 0, n as i16] {
        hhea.extend(v.to_be_bytes());
    }
    let mut maxp = 0x0001_0000u32.to_be_bytes().to_vec();
    for v in [n, points, contours, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0] {
        maxp.extend(v.to_be_bytes());
    }
    // One group to a letter (format 12 reaches every plane).
    let mut cmap = Vec::new();
    for v in [0u16, 1, 3, 10] {
        cmap.extend(v.to_be_bytes());
    }
    for v in [12u32, 12 << 16, 16 + 12 * letters.len() as u32, 0, letters.len() as u32] {
        cmap.extend(v.to_be_bytes());
    }
    for (i, d) in letters.iter().enumerate() {
        for v in [d.letter as u32, d.letter as u32, i as u32 + 1] {
            cmap.extend(v.to_be_bytes());
        }
    }
    let mut post = 0x0003_0000u32.to_be_bytes().to_vec();
    post.extend([0u8; 28]);
    let name = [0u8, 0, 0, 0, 0, 6].to_vec();
    let loca: Vec<u8> = loca.iter().flat_map(|v| v.to_be_bytes()).collect();
    file(&[
        (b"cmap", cmap),
        (b"glyf", glyf),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", hmtx),
        (b"loca", loca),
        (b"maxp", maxp),
        (b"name", name),
        (b"post", post),
    ])
}

/// The tables with their directory in front.
fn file(tables: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let n = tables.len() as u16;
    let fold = 1u16 << (15 - n.leading_zeros() as u16);
    let mut out = 0x0001_0000u32.to_be_bytes().to_vec();
    for v in [n, fold * 16, fold.trailing_zeros() as u16, n * 16 - fold * 16] {
        out.extend(v.to_be_bytes());
    }
    let mut at = 12 + 16 * tables.len();
    for (tag, data) in tables {
        let sum = data.chunks(4).fold(0u32, |s, c| {
            let mut word = [0u8; 4];
            word[..c.len()].copy_from_slice(c);
            s.wrapping_add(u32::from_be_bytes(word))
        });
        out.extend(*tag);
        for v in [sum, at as u32, data.len() as u32] {
            out.extend(v.to_be_bytes());
        }
        at += data.len().next_multiple_of(4);
    }
    for (_, data) in tables {
        out.extend(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

/// One outline, all of it straight lines.
fn glyph(out: &mut Vec<u8>, outline: &[Vec<(i16, i16)>]) {
    if outline.is_empty() {
        return;
    }
    let all = || outline.iter().flatten();
    let bound = |f: fn(&(i16, i16)) -> i16| (all().map(f).min().unwrap(), all().map(f).max().unwrap());
    let ((x0, x1), (y0, y1)) = (bound(|p| p.0), bound(|p| p.1));
    for v in [outline.len() as i16, x0, y0, x1, y1] {
        out.extend(v.to_be_bytes());
    }
    let mut end = 0u16;
    for c in outline {
        end += c.len() as u16;
        out.extend((end - 1).to_be_bytes());
    }
    out.extend([0, 0]);
    // (Every point on the curve, every step in two bytes.)
    out.extend(std::iter::repeat_n(1u8, end as usize));
    for axis in [|p: &(i16, i16)| p.0, |p: &(i16, i16)| p.1] {
        let mut last = 0;
        for v in all().map(axis) {
            out.extend((v - last).to_be_bytes());
            last = v;
        }
    }
    out.resize(out.len().next_multiple_of(4), 0);
}

/// The edges of what is covered, as closed loops of points (pixels, y down): marching squares over the
/// pixels' middles, holes the other way round.
fn trace(cover: &[u8], w: usize, h: usize) -> Vec<Vec<(f32, f32)>> {
    const HALF: f32 = 127.5;
    let at = |x: i32, y: i32| {
        let inside = x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h;
        if inside { cover[y as usize * w + x as usize] as f32 } else { 0.0 }
    };
    // Squares between four pixels; an edge across (between x and x+1 on row y) or down.
    let (cols, rows) = (w + 1, h + 1);
    let across = |x: usize, y: usize| y * (cols + 1) + x;
    let downs = (rows + 1) * (cols + 1);
    let down = |x: usize, y: usize| downs + y * (cols + 1) + x;
    let mut next = vec![u32::MAX; downs * 2];
    for y in 0..rows {
        for x in 0..cols {
            let (px, py) = (x as i32 - 1, y as i32 - 1);
            let [a, b, c, d] = [at(px, py), at(px + 1, py), at(px + 1, py + 1), at(px, py + 1)];
            let on = |v: f32| (v > HALF) as usize;
            let (t, r, u, l) = (across(x, y), down(x + 1, y), across(x, y + 1), down(x, y));
            let joined = a + b + c + d > HALF * 4.0;
            let pairs: &[(usize, usize)] = match on(a) * 8 + on(b) * 4 + on(c) * 2 + on(d) {
                1 => &[(l, u)],
                2 => &[(u, r)],
                3 => &[(l, r)],
                4 => &[(r, t)],
                5 if joined => &[(l, t), (r, u)],
                5 => &[(l, u), (r, t)],
                6 => &[(u, t)],
                7 => &[(l, t)],
                8 => &[(t, l)],
                9 => &[(t, u)],
                10 if joined => &[(t, r), (u, l)],
                10 => &[(t, l), (u, r)],
                11 => &[(t, r)],
                12 => &[(r, l)],
                13 => &[(r, u)],
                14 => &[(u, l)],
                _ => &[],
            };
            pairs.iter().for_each(|(from, to)| next[*from] = *to as u32);
        }
    }
    // Where the cover passes a half on an edge (in pixels' corners: a pixel's middle is half in).
    let point = |e: usize| {
        let (flat, e) = if e < downs { (true, e) } else { (false, e - downs) };
        let (x, y) = ((e % (cols + 1)) as i32 - 1, (e / (cols + 1)) as i32 - 1);
        let (p, q) = (at(x, y), if flat { at(x + 1, y) } else { at(x, y + 1) });
        let t = (HALF - p) / (q - p);
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        if flat { (x + t, y) } else { (x, y + t) }
    };
    let mut loops = Vec::new();
    for start in 0..next.len() {
        let (mut e, mut line) = (start, Vec::new());
        while next[e] != u32::MAX {
            line.push(point(e));
            e = std::mem::replace(&mut next[e], u32::MAX) as usize;
        }
        let line = simpler(&line);
        if line.len() > 2 {
            loops.push(line);
        }
    }
    loops
}

/// A closed loop with no more points than it takes to stay within `LOOSE` of it.
fn simpler(line: &[(f32, f32)]) -> Vec<(f32, f32)> {
    if line.len() < 4 {
        return line.to_vec();
    }
    let far = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
    let half = (1..line.len()).max_by(|i, j| far(line[0], line[*i]).total_cmp(&far(line[0], line[*j]))).unwrap();
    let mut keep = vec![false; line.len() + 1];
    (keep[0], keep[half]) = (true, true);
    let at = |i: usize| line[i % line.len()];
    let mut parts = vec![(0, half), (half, line.len())];
    while let Some((a, b)) = parts.pop() {
        let (p, q) = (at(a), at(b));
        let long = far(p, q).max(1e-6);
        let off = |i: usize| {
            let m = at(i);
            ((q.0 - p.0) * (m.1 - p.1) - (q.1 - p.1) * (m.0 - p.0)).abs() / long
        };
        let Some(i) = (a + 1..b).max_by(|i, j| off(*i).total_cmp(&off(*j))).filter(|i| off(*i) > LOOSE) else { continue };
        keep[i] = true;
        parts.extend([(a, i), (i, b)]);
    }
    (0..line.len()).filter(|i| keep[*i]).map(at).collect()
}

#[cfg(test)]
mod tests {
    use ab_glyph::Font;

    use super::*;

    const CELL: Cell = Cell { em: 40.0, width: 48, height: 52, left: 4.0, base: 40.0 };

    /// A letter drawn by a rule: covered where `f` is true, its edges smoothed.
    fn drawn(letter: char, f: impl Fn(f32, f32) -> bool) -> Drawn {
        let cover = (0..CELL.width * CELL.height).map(|i| {
            let (x, y) = ((i % CELL.width) as f32, (i / CELL.width) as f32);
            let hits = (0..16).filter(|k| f(x + (k % 4) as f32 / 4.0 + 0.125, y + (k / 4) as f32 / 4.0 + 0.125)).count();
            (hits * 255 / 16) as u8
        });
        Drawn { letter, advance: 40.0, cover: cover.collect() }
    }

    /// What comes out of the font is what was drawn: a ring with its hole, two strokes that cross, a
    /// speck; the same size, in the same place.
    #[test]
    fn letters_come_out_as_they_were_drawn() {
        let round = |x: f32, y: f32| (x - 24.0).hypot(y - 24.0);
        let letters = [
            drawn('口', |x, y| (9.0..16.0).contains(&round(x, y))),
            drawn('十', |x, y| {
                ((22.0..26.5).contains(&x) && (8.0..42.0).contains(&y)) || ((21.0..25.0).contains(&y) && (6.0..43.0).contains(&x))
            }),
            drawn('丶', |x, y| round(x, y) < 2.2),
            drawn('𠮷', |x, y| (10.0..30.0).contains(&x) && (x + 6.0..x + 11.0).contains(&y)),
        ];
        let bytes = font(&letters, CELL);
        let font = ab_glyph::FontRef::try_from_slice(&bytes).expect("a font");
        for d in &letters {
            let id = font.glyph_id(d.letter);
            assert!(id.0 > 0, "{} is in it", d.letter);
            assert_eq!(font.h_advance_unscaled(id), 1000.0);
            // Drawn again at the size it was drawn at.
            let scale = ab_glyph::PxScale::from(font.height_unscaled() * CELL.em / UNITS);
            let glyph = id.with_scale_and_position(scale, ab_glyph::point(CELL.left, CELL.base));
            let outline = font.outline_glyph(glyph).expect("an outline");
            let (box_, mut again) = (outline.px_bounds(), vec![0f32; CELL.width * CELL.height]);
            outline.draw(|x, y, c| {
                let (x, y) = (x as f32 + box_.min.x, y as f32 + box_.min.y);
                if x >= 0.0 && y >= 0.0 && (x as usize) < CELL.width && (y as usize) < CELL.height {
                    again[y as usize * CELL.width + x as usize] = c;
                }
            });
            let was: f32 = d.cover.iter().map(|c| *c as f32 / 255.0).sum();
            let off: f32 = d.cover.iter().zip(&again).map(|(a, b)| (*a as f32 / 255.0 - b).abs()).sum();
            assert!(off < 1.0 + was * 0.1, "{}: {off:.1} of {was:.1} pixels differ", d.letter);
        }
        assert_eq!(font.glyph_id('x').0, 0, "nothing else is");
    }
}
