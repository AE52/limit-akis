//! Kullanıcının ekran görüntüsünden kestiği parçayı sayfanın görüntüsünde arar. Yapay zekâ yok: gri tonlarda
//! normalleştirilmiş benzerlik (NCC). Ekran çözünürlüğü ya da yakınlaştırma farklı olabilir diye boyut da taranır.

use std::collections::HashMap;

#[derive(Clone)]
pub struct Gray { pub w: usize, pub h: usize, pub px: Vec<f32> }

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit { pub x: f64, pub y: f64, pub w: f64, pub h: f64, pub score: f32 }

#[derive(Debug, PartialEq)]
pub enum Found { Hit(Hit), Many, None(f32) }

/// Harf boyundaki en az benzeyen kare bile bu kadar tutmalı: "5 saat" yerine "8 saat"e basmaktansa durmak iyidir.
/// Gerçek düğmelerle ölçüldü: aynı düğme başka çözünürlükte bile 0,87'nin üstünde, tek rakamı farklı olan 0,72'nin altında.
pub const SURE: f32 = 0.8;
/// Bütün olarak bundan az benzeyen yer ayrıntılı incelenmez.
const LIKELY: f32 = 0.75;
/// Bu kadar yakın iki aday ayırt edilemez.
const TIE: f32 = 0.1;
const MAX_SIDE: usize = 16_384;

pub fn unbase64(text: &str) -> Option<Vec<u8>> {
    let (mut out, mut n, mut bits) = (Vec::with_capacity(text.len() / 4 * 3), 0u32, 0);
    for b in text.bytes().filter(|b| *b != b'=') {
        let v = match b { b'A'..=b'Z' => b - b'A', b'a'..=b'z' => b - b'a' + 26, b'0'..=b'9' => b - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None };
        n = n << 6 | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
            n &= (1 << bits) - 1;
        }
    }
    Some(out)
}

pub fn decode(bytes: &[u8]) -> Option<Gray> {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = d.read_info().ok()?;
    let (w, h) = (r.info().width as usize, r.info().height as usize);
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return None;
    }
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    let n = info.color_type.samples();
    let px = buf[..info.buffer_size()].chunks_exact(n).map(|p| {
        let v = |i: usize| f32::from(p[i]);
        if n >= 3 { 0.299 * v(0) + 0.587 * v(1) + 0.114 * v(2) } else { v(0) }
    }).collect::<Vec<_>>();
    (px.len() == w * h).then_some(Gray { w, h, px })
}

impl Gray {
    /// Alan ortalamasıyla küçültür, ara değerle büyütür.
    fn resized(&self, w: usize, h: usize) -> Gray {
        if (w, h) == (self.w, self.h) {
            return self.clone();
        }
        // Her hedef noktanın kaynakta kapladığı aralık ve ağırlıkları; satır ve sütun ayrı.
        let spans = |from: usize, to: usize| -> Vec<Vec<(usize, f32)>> {
            let k = from as f32 / to as f32;
            (0..to).map(|i| {
                if k > 1.0 {
                    let (a, b) = (i as f32 * k, ((i + 1) as f32 * k).min(from as f32));
                    (a as usize..(b.ceil() as usize).min(from)).map(|j| (j, ((j + 1) as f32).min(b) - (j as f32).max(a))).collect()
                } else {
                    let c = ((i as f32 + 0.5) * k - 0.5).clamp(0.0, (from - 1) as f32);
                    let j = c as usize;
                    vec![(j, 1.0 - c.fract()), ((j + 1).min(from - 1), c.fract())]
                }
            }).collect()
        };
        let mean = |s: &[(usize, f32)], at: &dyn Fn(usize) -> f32| {
            let (sum, all) = s.iter().fold((0.0, 0.0), |(v, t), (j, w)| (v + at(*j) * w, t + w));
            sum / all
        };
        let (xs, ys) = (spans(self.w, w), spans(self.h, h));
        let mut wide = Vec::with_capacity(w * self.h);
        for row in self.px.chunks_exact(self.w) {
            wide.extend(xs.iter().map(|s| mean(s, &|j| row[j])));
        }
        let mut px = Vec::with_capacity(w * h);
        for s in &ys {
            px.extend((0..w).map(|x| mean(s, &|j| wide[j * w + x])));
        }
        Gray { w, h, px }
    }

    fn crop(&self, x: usize, y: usize, w: usize, h: usize) -> Gray {
        Gray { w, h, px: (y..y + h).flat_map(|r| &self.px[r * self.w + x..r * self.w + x + w]).copied().collect() }
    }

    /// Yazının kenar yumuşatması ekrandan ekrana değişir: hafif bulanıklık onu eşitler. Sonuç ortalaması 0, sapması 1.
    fn even(&self) -> Gray {
        let at = |x: isize, y: isize| self.px[y.clamp(0, self.h as isize - 1) as usize * self.w + x.clamp(0, self.w as isize - 1) as usize];
        let mut px: Vec<f32> = (0..self.h as isize).flat_map(|y| (0..self.w as isize).map(move |x| (x, y))).map(|(x, y)| {
            [(-1, 1.0), (0, 2.0), (1, 1.0)].iter().map(|(dy, a)| [(-1, 1.0), (0, 2.0), (1, 1.0)].iter().map(|(dx, b)| a * b * at(x + dx, y + dy)).sum::<f32>()).sum::<f32>() / 16.0
        }).collect();
        let g = Gray { w: self.w, h: self.h, px: std::mem::take(&mut px) };
        let (m, s) = (g.px.iter().sum::<f32>() / g.px.len() as f32, g.spread().max(0.5));
        Gray { px: g.px.iter().map(|p| (p - m) / s).collect(), ..g }
    }

    fn spread(&self) -> f32 {
        let n = self.px.len() as f32;
        let m = self.px.iter().sum::<f32>() / n;
        (self.px.iter().map(|p| (p - m).powi(2)).sum::<f32>() / n).sqrt()
    }
}

/// Karşılaştırılacak noktalar: konumları ve ortalaması çıkarılmış, boyu 1 yapılmış değerleri.
struct Probe { at: Vec<(usize, usize, f32)>, w: usize, h: usize }

impl Probe {
    fn new(t: &Gray, most: usize) -> Option<Self> {
        let step = ((t.px.len() as f32 / most as f32).sqrt()).max(1.0);
        let line = |n: usize| (0..).map(move |i| ((i as f32 + 0.5) * step) as usize).take_while(move |&i| i < n);
        let mut at: Vec<_> = line(t.h).flat_map(|y| line(t.w).map(move |x| (x, y, t.px[y * t.w + x]))).collect();
        let mean = at.iter().map(|p| p.2).sum::<f32>() / at.len() as f32;
        let len = at.iter().map(|p| (p.2 - mean).powi(2)).sum::<f32>().sqrt();
        if at.len() < 12 || len < 1.0 {
            return None;
        }
        at.iter_mut().for_each(|p| p.2 = (p.2 - mean) / len);
        Some(Self { at, w: t.w, h: t.h })
    }

    fn score(&self, s: &Gray, x: usize, y: usize) -> f32 {
        let (mut sum, mut sq, mut cross) = (0f32, 0f32, 0f32);
        let base = y * s.w + x;
        for &(dx, dy, v) in &self.at {
            let p = s.px[base + dy * s.w + dx];
            sum += p;
            sq += p * p;
            cross += p * v;
        }
        let var = sq - sum * sum / self.at.len() as f32;
        // Düz zemin: bölme gürültüyü benzerlik gibi gösterir.
        if var < self.at.len() as f32 * 4.0 { 0.0 } else { cross / var.sqrt() }
    }

    /// Bütün konumların en iyileri; yan yana olanların yalnız en iyisi.
    fn sweep(&self, s: &Gray, keep: usize) -> Vec<(usize, usize, f32)> {
        if self.w > s.w || self.h > s.h {
            return vec![];
        }
        let (cols, rows) = (s.w - self.w + 1, s.h - self.h + 1);
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).min(rows).clamp(1, 8);
        let mut all: Vec<(usize, usize, f32)> = std::thread::scope(|scope| {
            let jobs: Vec<_> = (0..threads).map(|t| scope.spawn(move || {
                let mut best = vec![];
                for y in (t..rows).step_by(threads) {
                    for x in 0..cols {
                        let v = self.score(s, x, y);
                        if v > 0.45 { best.push((x, y, v)); }
                    }
                }
                best
            })).collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
        });
        all.sort_unstable_by(|a, b| b.2.total_cmp(&a.2));
        let mut out: Vec<(usize, usize, f32)> = vec![];
        for c in all {
            if out.len() == keep { break; }
            if out.iter().all(|o| o.0.abs_diff(c.0) > self.w / 3 || o.1.abs_diff(c.1) > self.h / 3) { out.push(c); }
        }
        out
    }
}

/// Kabaca aranan adaylar küçültülmüş görüntüde bulunur, sonra tam boyutta kesinleştirilir.
struct Search<'a> { page: &'a Gray, part: &'a Gray, small: HashMap<usize, Gray> }

impl Search<'_> {
    fn sized(&self, scale: f32, by: usize) -> (usize, usize) {
        let n = |v: usize| ((v as f32 * scale / by as f32).round() as usize).max(1);
        (n(self.part.w), n(self.part.h))
    }

    fn at(&mut self, scale: f32) -> Vec<Hit> {
        let page = self.page;
        let (w, h) = self.sized(scale, 1);
        if w > self.page.w || h > self.page.h || w.min(h) < 8 {
            return vec![];
        }
        // Küçük parça çok küçültülürse tanınmaz olur.
        let by = self.page.w.div_ceil(720).min(w.min(h) / 9).max(1);
        let small = self.small.entry(by).or_insert_with(|| self.page.resized(self.page.w / by, self.page.h / by));
        let (sw, sh) = (((w as f32 / by as f32).round() as usize).max(1), ((h as f32 / by as f32).round() as usize).max(1));
        let Some(rough) = Probe::new(&self.part.resized(sw, sh), 300) else { return vec![] };
        let seeds = rough.sweep(small, 10);
        let exact: Vec<_> = [0.98f32, 1.0, 1.02].iter().filter_map(|k| {
            let (w, h) = self.sized(scale * k, 1);
            Probe::new(&self.part.resized(w, h), 3000)
        }).collect();
        seeds.into_iter().filter_map(|(x, y, _)| {
            let around = |v: usize, max: usize| (v * by).saturating_sub(by + 1)..=(v * by + by + 1).min(max);
            let mut best = None::<Hit>;
            for p in exact.iter().filter(|p| p.w <= page.w && p.h <= page.h) {
                for y in around(y, page.h - p.h) {
                    for x in around(x, page.w - p.w) {
                        let score = p.score(page, x, y);
                        if best.is_none_or(|b| score > b.score) {
                            best = Some(Hit { x: x as f64, y: y as f64, w: p.w as f64, h: p.h as f64, score });
                        }
                    }
                }
            }
            best
        }).collect()
    }
}

/// Kare kare karşılaştırma; dönen, en az benzeyen karenin benzerliği. İkisi, çözünürlüğü düşük olanın boyunda bakılır.
fn worst(page: &Gray, part: &Gray, h: &Hit) -> f32 {
    let seen = page.crop(h.x as usize, h.y as usize, h.w as usize, h.h as usize);
    let (a, b) = if seen.w <= part.w { (part.resized(seen.w, seen.h).even(), seen.even()) } else { (part.even(), seen.resized(part.w, part.h).even()) };
    const T: usize = 8;
    let starts = |n: usize| (0..=n.saturating_sub(T)).step_by(T / 2).chain([n.saturating_sub(T)]);
    let (tw, th) = (T.min(a.w), T.min(a.h));
    let mut least = 1f32;
    for y in starts(a.h) {
        for x in starts(a.w) {
            let tile = |g: &Gray, x: usize, y: usize| {
                let t: Vec<f32> = (y..y + th).flat_map(|r| &g.px[r * g.w + x..r * g.w + x + tw]).copied().collect();
                let m = t.iter().sum::<f32>() / t.len() as f32;
                t.into_iter().map(|p| p - m).collect::<Vec<_>>()
            };
            let energy = |t: &[f32]| t.iter().map(|p| p * p).sum::<f32>();
            let (one, floor) = (tile(&a, x, y), 0.2 * (tw * th) as f32);
            let own = energy(&one);
            let mut best = f32::NEG_INFINITY;
            // Harfler ekranlar arasında bir iki piksel kayabilir.
            for v in y.saturating_sub(2)..=(y + 2).min(b.h - th) {
                for u in x.saturating_sub(2)..=(x + 2).min(b.w - tw) {
                    let two = tile(&b, u, v);
                    let off: f32 = one.iter().zip(&two).map(|(p, q)| (p - q).powi(2)).sum();
                    best = best.max(1.0 - off / (own + energy(&two) + floor));
                }
            }
            least = least.min(best);
        }
    }
    least
}

/// Bulunan yerin boyunu ve köşesini yakından ayarlar: taranan boylar yüzde birkaç şaşabilir.
fn settle(page: &Gray, part: &Gray, h: Hit) -> Hit {
    let mut best = h;
    for k in [0.97, 0.98, 0.99, 1.01, 1.02, 1.03] {
        let (w, t) = ((h.w * k).round() as usize, (h.w * k * part.h as f64 / part.w as f64).round() as usize);
        if w > page.w || t > page.h || w.min(t) < 8 {
            continue;
        }
        let Some(p) = Probe::new(&part.resized(w, t), 1500) else { continue };
        let near = |v: f64, max: usize| (v as usize).saturating_sub(4)..=(v as usize + 4).min(max);
        for y in near(h.y, page.h - t) {
            for x in near(h.x, page.w - w) {
                let score = p.score(page, x, y);
                if score > best.score + 0.002 {
                    best = Hit { x: x as f64, y: y as f64, w: w as f64, h: t as f64, score };
                }
            }
        }
    }
    best
}

/// Parça düz renkse None: aranacak bir şey yok. Bulunanın puanı, en az benzeyen karesininkidir.
pub fn find(page: &Gray, part: &Gray) -> Option<Found> {
    if part.spread() < 5.0 || part.w.min(part.h) < 8 {
        return None;
    }
    let mut s = Search { page, part, small: HashMap::new() };
    // Çoğu görüntü aynı ekrandan ya da iki kat çözünürlükten gelir; tarama yalnız onlar tutmazsa.
    let (mut hits, mut near): (Vec<Hit>, f32) = (vec![], 0.0);
    for group in [&[1.0f32, 0.5, 2.0][..], &sizes()] {
        let mut all: Vec<Hit> = group.iter().flat_map(|&scale| s.at(scale)).filter(|h| { near = near.max(h.score.min(0.99)); h.score >= LIKELY }).collect();
        all.sort_by(|a, b| b.score.total_cmp(&a.score));
        hits = all.into_iter().take(16).map(|h| settle(page, part, h)).map(|h| Hit { score: worst(page, part, &h), ..h }).filter(|h| h.score >= SURE).collect();
        if !hits.is_empty() {
            break;
        }
    }
    hits.sort_by(|a, b| b.score.total_cmp(&a.score));
    let Some(&best) = hits.first() else { return Some(Found::None(near)) };
    let far = |h: &Hit| (h.x - best.x).abs() > best.w / 3.0 || (h.y - best.y).abs() > best.h / 3.0;
    Some(if hits.iter().any(|h| far(h) && best.score - h.score < TIE) { Found::Many } else { Found::Hit(best) })
}

fn sizes() -> Vec<f32> {
    let mut all: Vec<f32> = (0..32).map(|i| 0.4 * 1.06f32.powi(i)).collect();
    all.sort_by(|a, b| a.ln().abs().total_cmp(&b.ln().abs()));
    all
}
