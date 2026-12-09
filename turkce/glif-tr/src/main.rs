//! glif-tr: GTA VI'nin Scaleform yazı tipi kütüphanelerine (gfxfontlib_*) eksik Türkçe harfleri ekler.
//!
//! Türkçe modda kullanılmayan Lehçe glif yuvaları Türkçe harfe çevrilir (kod tablosu sıralı kalır, glif
//! numaraları değişmez): Ę→Ğ, ę→ğ, Ł→İ, ł→ı, Ś→Ş, ś→ş. Şekiller yazı tipinin kendi parçalarından yapılır:
//! ş/Ş çengeli Ç/ç'den, İ noktası Ż'den, ı noktası çıkarılmış i'den, ğ/Ğ yayı aynı dosyada Türkçesi tam bir
//! yazı tipinden ölçeklenerek. Dosya boyu birebir korunur (arşivde yerinde yama için).
//!
//! Bu araç oyundan hiçbir veri taşımaz: kullanıcının kendi dosyasını okur, değiştirip yazar.
//! Python sürümünün (glif.py) birebir karşılığıdır; çıktısı onunla bayt bayt aynıdır.
//!
//! Kullanım: glif-tr <girdi.gfx> <cikti.gfx>

use std::collections::HashSet;
use std::process::ExitCode;

const HEDEF: [&str; 6] = [
    "pricedown",
    "pricedown_italic",
    "futura_book",
    "machine_pro",
    "gta_subtract",
    "bookman_oldstyle_bold",
];

#[derive(Clone, Copy)]
enum Yontem {
    Yay,
    Nokta,
    Noktasiz,
    Cengel,
}

/// (Lehçe yuva, Türkçe harf, taban harf, yöntem)
const DONUSUM: [(u16, u16, u8, Yontem); 6] = [
    (0x0118, 0x011E, b'G', Yontem::Yay),
    (0x0119, 0x011F, b'g', Yontem::Yay),
    (0x0141, 0x0130, b'I', Yontem::Nokta),
    (0x0142, 0x0131, b'i', Yontem::Noktasiz),
    (0x015A, 0x015E, b'S', Yontem::Cengel),
    (0x015B, 0x015F, b's', Yontem::Cengel),
];

/// NumFillBits 1, NumLineBits 0, bitiş kaydı.
const BOS_SEKIL: [u8; 2] = [0x10, 0x00];

// ------------------------------------------------------------------ bit okuma/yazma
struct BitOku<'a> {
    b: &'a [u8],
    p: usize,
    bit: u32,
}

impl<'a> BitOku<'a> {
    fn new(b: &'a [u8], p: usize) -> Self {
        BitOku { b, p, bit: 0 }
    }

    fn ub(&mut self, n: u32) -> u64 {
        let mut v = 0u64;
        for _ in 0..n {
            let byte = self.b[self.p];
            v = (v << 1) | ((byte >> (7 - self.bit)) & 1) as u64;
            self.bit += 1;
            if self.bit == 8 {
                self.bit = 0;
                self.p += 1;
            }
        }
        v
    }

    fn sb(&mut self, n: u32) -> i64 {
        let v = self.ub(n) as i64;
        if n > 0 && v & (1i64 << (n - 1)) != 0 {
            v - (1i64 << n)
        } else {
            v
        }
    }

    fn hizala(&mut self) {
        if self.bit != 0 {
            self.bit = 0;
            self.p += 1;
        }
    }
}

struct BitYaz {
    out: Vec<u8>,
    cur: u32,
    n: u32,
}

impl BitYaz {
    fn new() -> Self {
        BitYaz { out: Vec::new(), cur: 0, n: 0 }
    }

    fn ub(&mut self, v: u64, n: u32) {
        for i in (0..n).rev() {
            self.cur = (self.cur << 1) | ((v >> i) & 1) as u32;
            self.n += 1;
            if self.n == 8 {
                self.out.push(self.cur as u8);
                self.cur = 0;
                self.n = 0;
            }
        }
    }

    fn sb(&mut self, v: i64, n: u32) {
        let mask = if n >= 64 { u64::MAX } else { (1u64 << n) - 1 };
        self.ub((v as u64) & mask, n);
    }

    fn bitti(mut self) -> Vec<u8> {
        if self.n != 0 {
            self.out.push((self.cur << (8 - self.n)) as u8);
            self.cur = 0;
            self.n = 0;
        }
        self.out
    }
}

fn bit_length(x: u64) -> u32 {
    64 - x.leading_zeros()
}

/// İşaretli değerleri tutacak en az bit.
fn sbit(vals: &[i64]) -> u32 {
    let mut n = 1;
    for &v in vals {
        let need = if v >= 0 { bit_length(v as u64) + 1 } else { bit_length((-v - 1) as u64) + 1 };
        n = n.max(need);
    }
    n
}

// ------------------------------------------------------------------ şekil (SHAPE)
#[derive(Clone, Copy, PartialEq, Debug)]
enum Seg {
    L(i64, i64),
    Q(i64, i64, i64, i64),
}

type Nokta = (i64, i64);
type Kontur = (Nokta, Vec<Seg>);
type Stil = (Option<u64>, Option<u64>);
type Kutu = (i64, i64, i64, i64);

/// SHAPE -> (stil, konturlar). Mutlak koordinat. stil: ilk stil kaydının (fill0, fill1) değerleri.
fn sekil_oku(b: &[u8]) -> Result<(Stil, Vec<Kontur>), String> {
    let mut r = BitOku::new(b, 0);
    let nf = r.ub(4) as u32;
    let nl = r.ub(4) as u32;
    let (mut x, mut y) = (0i64, 0i64);
    let mut konturlar: Vec<Kontur> = Vec::new();
    let mut stil: Option<Stil> = None;
    loop {
        if r.ub(1) == 0 {
            let bay = r.ub(5);
            if bay == 0 {
                break;
            }
            let (yeni, ls, f1, f0, mv) = ((bay >> 4) & 1, (bay >> 3) & 1, (bay >> 2) & 1, (bay >> 1) & 1, bay & 1);
            if mv == 1 {
                let mb = r.ub(5) as u32;
                x = r.sb(mb);
                y = r.sb(mb);
            }
            let v0 = if f0 == 1 { Some(r.ub(nf)) } else { None };
            let v1 = if f1 == 1 { Some(r.ub(nf)) } else { None };
            if ls == 1 {
                r.ub(nl);
            }
            if yeni == 1 {
                return Err("yazi tipi seklinde yeni stil beklenmiyor".into());
            }
            if stil.is_none() {
                stil = Some((v0, v1));
            }
            konturlar.push(((x, y), Vec::new()));
        } else {
            if konturlar.is_empty() {
                konturlar.push(((x, y), Vec::new()));
            }
            if r.ub(1) == 1 {
                let nb = r.ub(4) as u32 + 2;
                let (dx, dy) = if r.ub(1) == 1 {
                    let dx = r.sb(nb);
                    let dy = r.sb(nb);
                    (dx, dy)
                } else if r.ub(1) == 1 {
                    (0, r.sb(nb))
                } else {
                    (r.sb(nb), 0)
                };
                x += dx;
                y += dy;
                konturlar.last_mut().unwrap().1.push(Seg::L(x, y));
            } else {
                let nb = r.ub(4) as u32 + 2;
                let cdx = r.sb(nb);
                let cdy = r.sb(nb);
                let adx = r.sb(nb);
                let ady = r.sb(nb);
                let (cx, cy) = (x + cdx, y + cdy);
                x = cx + adx;
                y = cy + ady;
                konturlar.last_mut().unwrap().1.push(Seg::Q(cx, cy, x, y));
            }
        }
    }
    let stil = stil.unwrap_or((None, Some(1)));
    Ok((stil, konturlar.into_iter().filter(|k| !k.1.is_empty()).collect()))
}

/// Bir konturun kenarlarını yazar (ilk nokta yazılmış olarak); son kalem konumunu döndürmez.
fn kenarlar_yaz(w: &mut BitYaz, bas: Nokta, seg: &[Seg]) {
    let (mut x, mut y) = bas;
    for s in seg {
        match *s {
            Seg::L(sx, sy) => {
                let (dx, dy) = (sx - x, sy - y);
                w.ub(1, 1);
                w.ub(1, 1);
                if dx != 0 && dy != 0 {
                    let nb = 2.max(sbit(&[dx, dy]));
                    w.ub((nb - 2) as u64, 4);
                    w.ub(1, 1);
                    w.sb(dx, nb);
                    w.sb(dy, nb);
                } else if dx == 0 {
                    let nb = 2.max(sbit(&[dy]));
                    w.ub((nb - 2) as u64, 4);
                    w.ub(0, 1);
                    w.ub(1, 1);
                    w.sb(dy, nb);
                } else {
                    let nb = 2.max(sbit(&[dx]));
                    w.ub((nb - 2) as u64, 4);
                    w.ub(0, 1);
                    w.ub(0, 1);
                    w.sb(dx, nb);
                }
                x = sx;
                y = sy;
            }
            Seg::Q(cx, cy, ax, ay) => {
                let (cdx, cdy, adx, ady) = (cx - x, cy - y, ax - cx, ay - cy);
                let nb = 2.max(sbit(&[cdx, cdy, adx, ady]));
                w.ub(1, 1);
                w.ub(0, 1);
                w.ub((nb - 2) as u64, 4);
                for v in [cdx, cdy, adx, ady] {
                    w.sb(v, nb);
                }
                x = ax;
                y = ay;
            }
        }
    }
}

fn sekil_yaz(stil: Stil, konturlar: &[Kontur]) -> Vec<u8> {
    let mut w = BitYaz::new();
    w.ub(1, 4);
    w.ub(0, 4);
    let (v0, v1) = stil;
    for (i, (bas, seg)) in konturlar.iter().enumerate() {
        w.ub(0, 1);
        let (f0, f1) = if i == 0 { (v0.is_some(), v1.is_some()) } else { (false, false) };
        w.ub(((f1 as u64) << 2) | ((f0 as u64) << 1) | 1, 5);
        let mb = sbit(&[bas.0, bas.1]);
        w.ub(mb as u64, 5);
        w.sb(bas.0, mb);
        w.sb(bas.1, mb);
        if f0 {
            w.ub(v0.unwrap(), 1);
        }
        if f1 {
            w.ub(v1.unwrap(), 1);
        }
        kenarlar_yaz(&mut w, *bas, seg);
    }
    w.ub(0, 6);
    w.bitti()
}

/// SHAPE'in bitiş kaydının bit konumu.
fn bitis_konumu(b: &[u8]) -> usize {
    let mut r = BitOku::new(b, 0);
    let nf = r.ub(4) as u32;
    let nl = r.ub(4) as u32;
    loop {
        let konum = r.p * 8 + r.bit as usize;
        if r.ub(1) == 0 {
            let bay = r.ub(5);
            if bay == 0 {
                return konum;
            }
            let (ls, f1, f0, mv) = ((bay >> 3) & 1, (bay >> 2) & 1, (bay >> 1) & 1, bay & 1);
            if mv == 1 {
                let mb = r.ub(5) as u32;
                r.sb(mb);
                r.sb(mb);
            }
            if f0 == 1 {
                r.ub(nf);
            }
            if f1 == 1 {
                r.ub(nf);
            }
            if ls == 1 {
                r.ub(nl);
            }
        } else if r.ub(1) == 1 {
            let nb = r.ub(4) as u32 + 2;
            if r.ub(1) == 1 {
                r.sb(nb);
                r.sb(nb);
            } else {
                r.ub(1);
                r.sb(nb);
            }
        } else {
            let nb = r.ub(4) as u32 + 2;
            for _ in 0..4 {
                r.sb(nb);
            }
        }
    }
}

/// Taban glifin özgün bit dizisi (bitiş kaydına kadar, birebir) + aksan konturları + bitiş. Özgün baytlar
/// aynı kaldığı için sıkıştırıcı onları aynı parçadaki taban glife geri başvuru olarak kodlar.
fn sekil_ekle(taban_bayt: &[u8], aksan: &[Kontur]) -> Vec<u8> {
    let konum = bitis_konumu(taban_bayt);
    let mut w = BitYaz::new();
    let mut r = BitOku::new(taban_bayt, 0);
    for _ in 0..konum {
        let bit = r.ub(1);
        w.ub(bit, 1);
    }
    for (bas, seg) in aksan {
        w.ub(0, 1);
        w.ub(0b00001, 5); // yalnız MoveTo (dolgu stili sürer)
        let mb = sbit(&[bas.0, bas.1]);
        w.ub(mb as u64, 5);
        w.sb(bas.0, mb);
        w.sb(bas.1, mb);
        kenarlar_yaz(&mut w, *bas, seg);
    }
    w.ub(0, 6);
    w.bitti()
}

fn noktalar(k: &Kontur) -> Vec<Nokta> {
    let mut p = vec![k.0];
    for s in &k.1 {
        match *s {
            Seg::L(x, y) => p.push((x, y)),
            Seg::Q(cx, cy, x, y) => {
                p.push((cx, cy));
                p.push((x, y));
            }
        }
    }
    p
}

fn kutu(konturlar: &[Kontur]) -> Kutu {
    let ps: Vec<Nokta> = konturlar.iter().flat_map(noktalar).collect();
    if ps.is_empty() {
        return (0, 0, 0, 0);
    }
    let minx = ps.iter().map(|q| q.0).min().unwrap();
    let maxx = ps.iter().map(|q| q.0).max().unwrap();
    let miny = ps.iter().map(|q| q.1).min().unwrap();
    let maxy = ps.iter().map(|q| q.1).max().unwrap();
    (minx, maxx, miny, maxy)
}

/// Python'un int(round(...)) karşılığı: yarıda çifte yuvarlar.
fn yuvarla(v: f64) -> i64 {
    v.round_ties_even() as i64
}

fn donustur(konturlar: &[Kontur], sx: f64, sy: f64, tx: f64, ty: f64) -> Vec<Kontur> {
    let f = |x: i64, y: i64| (yuvarla(x as f64 * sx + tx), yuvarla(y as f64 * sy + ty));
    konturlar
        .iter()
        .map(|(bas, seg)| {
            let nb = f(bas.0, bas.1);
            let ns = seg
                .iter()
                .map(|s| match *s {
                    Seg::L(x, y) => {
                        let (a, b) = f(x, y);
                        Seg::L(a, b)
                    }
                    Seg::Q(cx, cy, x, y) => {
                        let (a, b) = f(cx, cy);
                        let (c, d) = f(x, y);
                        Seg::Q(a, b, c, d)
                    }
                })
                .collect();
            (nb, ns)
        })
        .collect()
}

fn ters(k: &Kontur) -> Kontur {
    let (bas, seg) = k;
    let mut pts = vec![*bas];
    for s in seg {
        pts.push(match *s {
            Seg::L(x, y) => (x, y),
            Seg::Q(_, _, x, y) => (x, y),
        });
    }
    let mut out = Vec::new();
    for i in (0..seg.len()).rev() {
        let hedef = pts[i];
        out.push(match seg[i] {
            Seg::L(..) => Seg::L(hedef.0, hedef.1),
            Seg::Q(cx, cy, _, _) => Seg::Q(cx, cy, hedef.0, hedef.1),
        });
    }
    (*pts.last().unwrap(), out)
}

fn gruplar(liste: &[usize]) -> Vec<(usize, usize)> {
    let mut s = liste.to_vec();
    s.sort_unstable();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for i in s {
        match out.last_mut() {
            Some(son) if i == son.1 + 1 => son.1 = i,
            _ => out.push((i, i)),
        }
    }
    out
}

// ------------------------------------------------------------------ küçük okuyucular
fn u16_at(b: &[u8], p: usize) -> u16 {
    u16::from_le_bytes([b[p], b[p + 1]])
}
fn i16_at(b: &[u8], p: usize) -> i16 {
    i16::from_le_bytes([b[p], b[p + 1]])
}
fn u32_at(b: &[u8], p: usize) -> u32 {
    u32::from_le_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]])
}

// ------------------------------------------------------------------ DefineFont3
struct Font {
    ham: Vec<u8>,
    ad: String,
    sekiller: Vec<Vec<u8>>,
    tab: usize,
    genis: bool,
    ofs: Vec<u32>,
    kod_p: usize,
    kodlar: Vec<u16>,
    duzen: bool,
    ilerle_p: usize,
    ilerle: Vec<i16>,
    kutular: Vec<Kutu>,
    kutu_yer: Vec<(usize, usize)>,
    kern_p: usize,
    kern: Vec<(u16, u16, i16)>,
}

impl Font {
    fn oku(b: &[u8]) -> Font {
        let bay = b[2];
        let nl = b[4] as usize;
        let ad_bayt = &b[5..5 + nl];
        let ad: String = ad_bayt.iter().map(|&c| c as char).collect::<String>().trim_end_matches('\0').to_string();
        let mut q = 5 + nl;
        let n = u16_at(b, q) as usize;
        q += 2;
        let tab = q;
        let genis = bay & 0x08 != 0;
        let mut ofs = Vec::with_capacity(n + 1);
        let kt;
        if genis {
            for i in 0..n {
                ofs.push(u32_at(b, q + 4 * i));
            }
            q += 4 * n;
            kt = u32_at(b, q);
        } else {
            for i in 0..n {
                ofs.push(u16_at(b, q + 2 * i) as u32);
            }
            q += 2 * n;
            kt = u16_at(b, q) as u32;
        }
        ofs.push(kt);
        let sekiller = (0..n).map(|i| b[tab + ofs[i] as usize..tab + ofs[i + 1] as usize].to_vec()).collect();
        let mut p = tab + kt as usize;
        let kod_p = p;
        let kodlar: Vec<u16> = (0..n).map(|i| u16_at(b, p + 2 * i)).collect();
        p += 2 * n;
        let duzen = bay & 0x80 != 0;
        let mut f = Font {
            ham: b.to_vec(),
            ad,
            sekiller,
            tab,
            genis,
            ofs,
            kod_p,
            kodlar,
            duzen,
            ilerle_p: 0,
            ilerle: Vec::new(),
            kutular: Vec::new(),
            kutu_yer: Vec::new(),
            kern_p: 0,
            kern: Vec::new(),
        };
        if duzen {
            p += 6; // ascent, descent, leading
            f.ilerle_p = p;
            f.ilerle = (0..n).map(|i| i16_at(b, p + 2 * i)).collect();
            p += 2 * n;
            let mut r = BitOku::new(b, p);
            for _ in 0..n {
                let once = r.p;
                let nb = r.ub(5) as u32;
                let k = (r.sb(nb), r.sb(nb), r.sb(nb), r.sb(nb));
                f.kutular.push(k);
                r.hizala();
                f.kutu_yer.push((once, r.p - once));
            }
            p = r.p;
            let kc = u16_at(b, p) as usize;
            p += 2;
            f.kern_p = p;
            f.kern = (0..kc).map(|i| (u16_at(b, p + 6 * i), u16_at(b, p + 6 * i + 2), i16_at(b, p + 6 * i + 4))).collect();
        }
        f
    }

    fn glif(&self, kod: u16) -> Option<usize> {
        self.kodlar.iter().position(|&k| k == kod)
    }

    fn sekil(&self, kod: u16) -> Option<(Stil, Vec<Kontur>)> {
        self.glif(kod).map(|i| sekil_oku(&self.sekiller[i]).expect("sekil okunamadi"))
    }

    /// Değişiklikleri özgün etiket baytlarına yerinde yazar: yalnız değişen gliflerin aralığındaki şekil baytları
    /// yeniden dizilir (artan yer aralığın sonunda sıfır), kod/ilerleme/sınır kutusu/kerning kayıtları boyu
    /// değişmeden güncellenir. Başaramazsa None.
    fn yerinde(&self, eski_kodlar: &[u16]) -> Option<Vec<u8>> {
        let mut b = self.ham.clone();
        let n = self.sekiller.len();
        let ozgun = |i: usize| &self.ham[self.tab + self.ofs[i] as usize..self.tab + self.ofs[i + 1] as usize];
        let degisen: Vec<usize> = (0..n).filter(|&i| self.sekiller[i].as_slice() != ozgun(i)).collect();
        if degisen.is_empty() {
            return Some(b);
        }
        for (a, z) in gruplar(&degisen) {
            let (bas, son) = (self.ofs[a] as usize, self.ofs[z + 1] as usize);
            let dizi: Vec<u8> = self.sekiller[a..=z].concat();
            if dizi.len() > son - bas {
                return None;
            }
            let mut o = bas;
            for i in a..=z {
                let yer = self.tab + if self.genis { 4 } else { 2 } * i;
                if self.genis {
                    b[yer..yer + 4].copy_from_slice(&(o as u32).to_le_bytes());
                } else {
                    b[yer..yer + 2].copy_from_slice(&u16::try_from(o).expect("ofset 16 bite sigmadi").to_le_bytes());
                }
                o += self.sekiller[i].len();
            }
            let hedef = &mut b[self.tab + bas..self.tab + son];
            hedef[..dizi.len()].copy_from_slice(&dizi);
            hedef[dizi.len()..].fill(0);
        }
        for i in 0..n {
            if self.kodlar[i] != eski_kodlar[i] {
                b[self.kod_p + 2 * i..self.kod_p + 2 * i + 2].copy_from_slice(&self.kodlar[i].to_le_bytes());
            }
        }
        if self.duzen {
            for i in 0..n {
                b[self.ilerle_p + 2 * i..self.ilerle_p + 2 * i + 2].copy_from_slice(&self.ilerle[i].to_le_bytes());
            }
            for &i in &degisen {
                let (yer, boy) = self.kutu_yer[i];
                let k = self.kutular[i];
                let vals = [k.0, k.1, k.2, k.3];
                for nb in 1u32..32 {
                    if (5 + 4 * nb as usize + 7) / 8 == boy && sbit(&vals) <= nb {
                        let mut w = BitYaz::new();
                        w.ub(nb as u64, 5);
                        for v in vals {
                            w.sb(v, nb);
                        }
                        let yaz = w.bitti();
                        b[yer..yer + boy].copy_from_slice(&yaz);
                        break;
                    }
                }
            }
            for (j, &(k1, k2, v)) in self.kern.iter().enumerate() {
                let p = self.kern_p + 6 * j;
                b[p..p + 2].copy_from_slice(&k1.to_le_bytes());
                b[p + 2..p + 4].copy_from_slice(&k2.to_le_bytes());
                b[p + 4..p + 6].copy_from_slice(&v.to_le_bytes());
            }
        }
        Some(b)
    }
}

// ------------------------------------------------------------------ etiketler
/// (ilk etiketin konumu, [(kod, konum, başlık boyu, gövde boyu)], son konum)
fn etiketler(d: &[u8]) -> (usize, Vec<(u16, usize, usize, usize)>, usize) {
    let nbits = (d[8] >> 3) as usize;
    let mut p = 8 + (5 + 4 * nbits + 7) / 8 + 4;
    let bas = p;
    let mut out = Vec::new();
    while p + 2 <= d.len() {
        let ka = u16_at(d, p);
        let kod = ka >> 6;
        let mut boy = (ka & 0x3F) as usize;
        let uzun = boy == 0x3F;
        let h = if uzun { 6 } else { 2 };
        if uzun {
            boy = u32_at(d, p + 2) as usize;
        }
        out.push((kod, p, h, boy));
        p += h + boy;
        if kod == 0 {
            break;
        }
    }
    (bas, out, p)
}

// ------------------------------------------------------------------ harf yapımı
/// tam'da olup taban'da olmayan konturlar (aksan): tabandaki her kontura karşılık gelen en yakın kutuyu çıkarır.
fn ekstra(tam: &[Kontur], taban: &[Kontur]) -> Vec<Kontur> {
    let mut kalan = tam.to_vec();
    for t in taban.iter().map(|k| kutu(std::slice::from_ref(k))) {
        let mut en = 0;
        let mut en_d = i64::MAX;
        for (i, k) in kalan.iter().enumerate() {
            let u = kutu(std::slice::from_ref(k));
            let d = (u.0 - t.0).abs() + (u.1 - t.1).abs() + (u.2 - t.2).abs() + (u.3 - t.3).abs();
            if d < en_d {
                en_d = d;
                en = i;
            }
        }
        kalan.remove(en);
    }
    kalan
}

fn merkez_x(konturlar: &[Kontur]) -> f64 {
    let k = kutu(konturlar);
    (k.0 + k.1) as f64 / 2.0
}

type YayKaynagi = [(Stil, Vec<Kontur>, Vec<Kontur>); 2]; // [G, g]: (stil, yay, taban)

/// (stil, konturlar, aksan): aksan None ise konturlar yeni şeklin tamamıdır.
fn harf_yap(f: &Font, yontem: Yontem, taban_kod: u8, kaynak_yay: &YayKaynagi) -> (Stil, Vec<Kontur>, Option<Vec<Kontur>>) {
    let (stil, taban) = f.sekil(taban_kod as u16).expect("taban harf yok");
    match yontem {
        Yontem::Cengel => {
            let (ck, c_) = if taban_kod == b'S' { (0x00C7, b'C') } else { (0x00E7, b'c') };
            let (_, cc) = f.sekil(ck).expect("C-cedilla yok");
            let (_, c0) = f.sekil(c_ as u16).expect("C yok");
            let mut aks = if cc.len() > c0.len() { ekstra(&cc, &c0) } else { Vec::new() };
            if !aks.is_empty() {
                aks = donustur(&aks, 1.0, 1.0, merkez_x(&taban) - merkez_x(&c0), 0.0);
            } else if f.glif(0x00B8).is_some() {
                // çengel C ile tek kontur (machine_pro): yazı tipinin ayrı çengel glifi (U+00B8) harfin altına ortalanır
                let (_, ced) = f.sekil(0x00B8).unwrap();
                aks = donustur(&ced, 1.0, 1.0, merkez_x(&taban) - merkez_x(&ced), 0.0);
            }
            (stil, taban, Some(aks))
        }
        Yontem::Noktasiz => {
            if taban.len() < 2 {
                return (stil, taban, None);
            }
            // en yukarıdaki (kutusunun alt kenarı en küçük): ilk en küçük
            let mut ust = 0;
            let mut en = i64::MAX;
            for (i, k) in taban.iter().enumerate() {
                let v = kutu(std::slice::from_ref(k)).3;
                if v < en {
                    en = v;
                    ust = i;
                }
            }
            let kalan = taban.iter().enumerate().filter(|(i, _)| *i != ust).map(|(_, k)| k.clone()).collect();
            (stil, kalan, None)
        }
        Yontem::Nokta => {
            let (_, zd) = f.sekil(0x017B).expect("Z-dot yok");
            let (_, z0) = f.sekil(b'Z' as u16).expect("Z yok");
            let aks = ekstra(&zd, &z0);
            let aks = donustur(&aks, 1.0, 1.0, merkez_x(&taban) - merkez_x(&z0), 0.0);
            (stil, taban, Some(aks))
        }
        Yontem::Yay => {
            let (kstil, yay, ktaban) = &kaynak_yay[if taban_kod == b'G' { 0 } else { 1 }];
            // ölçek: kaynak taban harfinin genişliği / yüksekliği -> hedefinki
            let (kk, tk) = (kutu(ktaban), kutu(&taban));
            let sx = (tk.1 - tk.0) as f64 / 1.max(kk.1 - kk.0) as f64;
            let sy = (tk.3 - tk.2) as f64 / 1.max(kk.3 - kk.2) as f64;
            let (mn, mx) = if sy < sx { (sy, sx) } else { (sx, sy) };
            let s = mn * 0.9 + mx * 0.1;
            let yk = kutu(yay);
            let bosluk = (kk.2 - yk.3) as f64 * s; // kaynakta yay ile harf arası
            let yeni = donustur(yay, s, s, 0.0, 0.0);
            let yk2 = kutu(&yeni);
            let tx = merkez_x(&taban) - (yk2.0 + yk2.1) as f64 / 2.0;
            let ty = (tk.2 as f64 - bosluk) - yk2.3 as f64;
            let mut yeni = donustur(&yeni, 1.0, 1.0, tx, ty);
            // dolgu yönü: kaynak yazı tipinin stili hedefinkinden farklıysa konturları ters çevir
            if kstil.0.is_none() != stil.0.is_none() {
                yeni = yeni.iter().map(ters).collect();
            }
            (stil, taban, Some(yeni))
        }
    }
}

/// Türkçesi tam bir yazı tipinden yay konturları.
fn yay_kaynagi(fontlar: &[Font]) -> Option<(String, YayKaynagi)> {
    let tercih = ["gta_art_deco_bold", "gta_art_deco_condensed_bold", "robin_pro_bold", "gta_art_deco_regular", "robin_pro_regular"];
    for ad in tercih {
        for f in fontlar {
            if f.ad == ad && [0x011E, 0x011F, b'G' as u16, b'g' as u16].iter().all(|&k| f.glif(k).is_some()) {
                let al = |buyuk: u16, taban: u8| {
                    let (stil, tam) = f.sekil(buyuk).unwrap();
                    let (_, t0) = f.sekil(taban as u16).unwrap();
                    let yay = ekstra(&tam, &t0);
                    (stil, yay, t0)
                };
                return Some((ad.to_string(), [al(0x011E, b'G'), al(0x011F, b'g')]));
            }
        }
    }
    None
}

/// Glifleri boşaltır; düzen bilgisi varsa boş gliflerin kerning çiftleri bir önceki geçerli kaydın kopyası olur
/// (sıra bozulmasın, iyi sıkışsın).
fn bosalt(f: &mut Font, bos_kodlar: &mut HashSet<u16>, kodlar: &[u16]) {
    for &kod in kodlar {
        if let Some(j) = f.glif(kod) {
            f.sekiller[j] = BOS_SEKIL.to_vec();
            bos_kodlar.insert(kod);
            if f.duzen {
                f.kutular[j] = (0, 0, 0, 0);
                f.ilerle[j] = 0;
            }
        }
    }
    if f.duzen {
        let mut yeni = Vec::with_capacity(f.kern.len());
        let mut onceki: Option<(u16, u16, i16)> = None;
        for &k in &f.kern {
            if bos_kodlar.contains(&k.0) || bos_kodlar.contains(&k.1) {
                yeni.push(onceki.unwrap_or(k));
            } else {
                yeni.push(k);
                onceki = Some(k);
            }
        }
        f.kern = yeni;
    }
}

fn calis(giris: &str, cikis: &str) -> Result<(), String> {
    let d = std::fs::read(giris).map_err(|e| format!("{giris} okunamadi: {e}"))?;
    if d.len() < 13 || &d[..3] != b"GFX" {
        return Err(format!("{giris}: sikistirilmamis bir GFX dosyasi degil"));
    }
    let (bas, tags, son) = etiketler(&d);
    let mut fontlar: Vec<Font> = tags.iter().filter(|t| t.0 == 75).map(|&(_, p, h, boy)| Font::oku(&d[p + h..p + h + boy])).collect();
    let kaynak = yay_kaynagi(&fontlar);
    println!("yay kaynagi: {}", kaynak.as_ref().map_or("None", |k| k.0.as_str()));
    let mut out: Vec<u8> = Vec::with_capacity(d.len());
    out.extend_from_slice(&d[..bas]);
    let mut fi = 0;
    let mut degisen = 0;
    for &(kod, p, h, boy) in &tags {
        let ham = &d[p..p + h + boy];
        if kod != 75 {
            out.extend_from_slice(ham);
            continue;
        }
        let f = &mut fontlar[fi];
        fi += 1;
        let eski_kodlar = f.kodlar.clone();
        let Some((_, kaynak_yay)) = kaynak.as_ref() else {
            out.extend_from_slice(ham);
            continue;
        };
        if !HEDEF.contains(&f.ad.as_str()) || DONUSUM.iter().any(|d| f.glif(d.0).is_none()) {
            // Türkçesi tam (ya da Latin dışı) yazı tipi: dokunulmaz (arşivde değişen parça sayısı en az kalsın)
            out.extend_from_slice(ham);
            continue;
        }
        let mut yeni: Vec<(u16, u16, u8, Vec<u8>, Kutu)> = Vec::new();
        for &(eski, tr, taban, yontem) in &DONUSUM {
            let (stil, kont, aks) = harf_yap(f, yontem, taban, kaynak_yay);
            match aks {
                None => {
                    let sekil = sekil_yaz(stil, &kont);
                    yeni.push((eski, tr, taban, sekil, kutu(&kont)));
                }
                Some(aks) => {
                    // taban glifin özgün baytları + aksan (sıkıştırıcının taban glife geri başvurusu için)
                    let ozgun = f.sekiller[f.glif(taban as u16).unwrap()].clone();
                    let sekil = sekil_ekle(&ozgun, &aks);
                    let mut hepsi = kont.clone();
                    hepsi.extend(aks.iter().cloned());
                    yeni.push((eski, tr, taban, sekil, kutu(&hepsi)));
                }
            }
        }
        let mut bos_kodlar = HashSet::new();
        // Desteklenen dillerin (Lehçe artık Türkçe) hiçbirinde kullanılmayan glifler baştan boşalır: hem yeni harflere
        // yer açar hem aynı arşiv parçasında sıfır oluşturur (parçanın sığması için).
        bosalt(
            f,
            &mut bos_kodlar,
            &[0x0104, 0x0105, 0x0106, 0x0107, 0x0110, 0x0143, 0x0144, 0x0160, 0x0161, 0x0168, 0x0169, 0x016A, 0x016B, 0x016E, 0x016F, 0x0179, 0x017A, 0x017B, 0x017C],
        );
        for (eski, tr, taban, sekil, k) in &yeni {
            let i = eski_kodlar.iter().position(|c| c == eski).unwrap();
            let ti = f.glif(*taban as u16).unwrap();
            f.sekiller[i] = sekil.clone();
            f.kodlar[i] = *tr;
            if f.duzen {
                f.ilerle[i] = f.ilerle[ti];
                f.kutular[i] = *k;
                let (e, t) = (*eski, *tr);
                for kk in f.kern.iter_mut() {
                    if kk.0 == e {
                        kk.0 = t;
                    }
                    if kk.1 == e {
                        kk.1 = t;
                    }
                }
            }
        }
        if !f.kodlar.windows(2).all(|w| w[0] <= w[1]) {
            return Err(format!("{}: kod tablosu sirasi bozuldu", f.ad));
        }
        let mut govde = f.yerinde(&eski_kodlar);
        if govde.is_none() {
            // Ş ş grubu sığmadı: hemen ardındaki S-caron, s-caron
            bosalt(f, &mut bos_kodlar, &[0x0160, 0x0161]);
            govde = f.yerinde(&eski_kodlar);
            if govde.is_some() {
                println!("   (S-caron bosaltildi) {}", f.ad);
            }
        }
        if govde.is_none() {
            // Ğ ğ grubu sığmadı: hemen önündeki D-stroke ve A/C-ogonek/acute
            bosalt(f, &mut bos_kodlar, &[0x0110, 0x0104, 0x0105, 0x0106, 0x0107]);
            govde = f.yerinde(&eski_kodlar);
            if govde.is_some() {
                println!("   (D-stroke, A/C-ogonek/acute bosaltildi) {}", f.ad);
            }
        }
        let Some(govde) = govde else {
            println!("SIGMADI {}", f.ad);
            out.extend_from_slice(ham);
            continue;
        };
        if govde.len() != boy {
            return Err(format!("{}: govde boyu degisti", f.ad));
        }
        out.extend_from_slice(&ham[..h]);
        out.extend_from_slice(&govde);
        degisen += 1;
        println!("{:<24} {} glif yenilendi (yerinde)", f.ad, yeni.len());
    }
    out.extend_from_slice(&d[son..]);
    if out.len() != d.len() {
        return Err(format!("cikti boyu {} != girdi boyu {}", out.len(), d.len()));
    }
    std::fs::write(cikis, &out).map_err(|e| format!("{cikis} yazilamadi: {e}"))?;
    println!("yazildi {} ({} bayt, {} yazi tipi degisti)", cikis, out.len(), degisen);
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("kullanim: glif-tr <girdi.gfx> <cikti.gfx>");
        return ExitCode::from(2);
    }
    match calis(&args[1], &args[2]) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("hata: {e}");
            ExitCode::FAILURE
        }
    }
}
