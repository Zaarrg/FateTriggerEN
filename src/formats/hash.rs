// Hashes stored in LocRes files and used by the pak path index.
// - text_key_hash: UE5 TextKeyUtil::HashString = CityHash64 (v1.1) of UTF-16LE, folded to 32 bits
// - source_hash: FTextLocalizationResource::HashString = CRC32 of the string as UTF-32LE
// - path_hash: FPakFile::HashPath = FNV-64 of the lowercase path as UTF-16LE plus the pak seed

const K1: u64 = 0xb492b66fbe98f273;
const K2: u64 = 0x9ae16a3b2f90404f;
const MUL: u64 = 0x9ddfea08eb382d69;

pub fn text_key_hash(text: &str) -> u32 {
    if text.is_empty() {
        return 0;
    }
    let hash = city64(&utf16(text));
    (hash as u32).wrapping_add(((hash >> 32) as u32).wrapping_mul(23))
}

pub fn source_hash(text: &str) -> u32 {
    let bytes: Vec<u8> = text.chars().flat_map(|c| (c as u32).to_le_bytes()).collect();
    crc32fast::hash(&bytes)
}

pub fn path_hash(path: &str, seed: u64) -> u64 {
    utf16(&path.to_lowercase())
        .iter()
        .fold(0xcbf29ce484222325u64.wrapping_add(seed), |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn f64(s: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(s[i..i + 8].try_into().unwrap())
}

fn f32(s: &[u8], i: usize) -> u64 {
    u32::from_le_bytes(s[i..i + 4].try_into().unwrap()) as u64
}

fn smix(v: u64) -> u64 {
    v ^ (v >> 47)
}

fn h16(u: u64, v: u64, mul: u64) -> u64 {
    let a = smix((u ^ v).wrapping_mul(mul));
    let b = smix((v ^ a).wrapping_mul(mul));
    b.wrapping_mul(mul)
}

fn city64(s: &[u8]) -> u64 {
    let n = s.len();
    match n {
        0..=16 => len0to16(s),
        17..=32 => len17to32(s),
        33..=64 => len33to64(s),
        _ => long(s),
    }
}

fn len0to16(s: &[u8]) -> u64 {
    let n = s.len();
    let mul = K2.wrapping_add(n as u64 * 2);
    if n >= 8 {
        let a = f64(s, 0).wrapping_add(K2);
        let b = f64(s, n - 8);
        let c = b.rotate_right(37).wrapping_mul(mul).wrapping_add(a);
        let d = a.rotate_right(25).wrapping_add(b).wrapping_mul(mul);
        return h16(c, d, mul);
    }
    if n >= 4 {
        return h16((n as u64).wrapping_add(f32(s, 0) << 3), f32(s, n - 4), mul);
    }
    if n > 0 {
        let y = s[0] as u64 + ((s[n >> 1] as u64) << 8);
        let z = n as u64 + ((s[n - 1] as u64) << 2);
        return smix(y.wrapping_mul(K2) ^ z.wrapping_mul(0xc949d7c7509e6557)).wrapping_mul(K2);
    }
    K2
}

fn len17to32(s: &[u8]) -> u64 {
    let n = s.len();
    let mul = K2.wrapping_add(n as u64 * 2);
    let a = f64(s, 0).wrapping_mul(K1);
    let b = f64(s, 8);
    let c = f64(s, n - 8).wrapping_mul(mul);
    let d = f64(s, n - 16).wrapping_mul(K2);
    let u = a.wrapping_add(b).rotate_right(43).wrapping_add(c.rotate_right(30)).wrapping_add(d);
    let v = a.wrapping_add(b.wrapping_add(K2).rotate_right(18)).wrapping_add(c);
    h16(u, v, mul)
}

fn len33to64(s: &[u8]) -> u64 {
    let n = s.len();
    let mul = K2.wrapping_add(n as u64 * 2);
    let a = f64(s, 0).wrapping_mul(K2);
    let b = f64(s, 8);
    let c = f64(s, n - 24);
    let d = f64(s, n - 32);
    let e = f64(s, 16).wrapping_mul(K2);
    let f = f64(s, 24).wrapping_mul(9);
    let g = f64(s, n - 8);
    let h = f64(s, n - 16).wrapping_mul(mul);
    let u = a.wrapping_add(g).rotate_right(43).wrapping_add(b.rotate_right(30).wrapping_add(c).wrapping_mul(9));
    let v = (a.wrapping_add(g) ^ d).wrapping_add(f).wrapping_add(1);
    let w = u.wrapping_add(v).wrapping_mul(mul).swap_bytes().wrapping_add(h);
    let x = e.wrapping_add(f).rotate_right(42).wrapping_add(c);
    let y = v.wrapping_add(w).wrapping_mul(mul).swap_bytes().wrapping_add(g).wrapping_mul(mul);
    let z = e.wrapping_add(f).wrapping_add(c);
    let a = x.wrapping_add(z).wrapping_mul(mul).wrapping_add(y).swap_bytes().wrapping_add(b);
    let b = smix(z.wrapping_add(a).wrapping_mul(mul).wrapping_add(d).wrapping_add(h)).wrapping_mul(mul);
    b.wrapping_add(x)
}

fn weak(s: &[u8], i: usize, a: u64, b: u64) -> (u64, u64) {
    let (w, x, y, z) = (f64(s, i), f64(s, i + 8), f64(s, i + 16), f64(s, i + 24));
    let a = a.wrapping_add(w);
    let b = b.wrapping_add(a).wrapping_add(z).rotate_right(21);
    let c = a;
    let a = a.wrapping_add(x).wrapping_add(y);
    let b = b.wrapping_add(a.rotate_right(44));
    (a.wrapping_add(z), b.wrapping_add(c))
}

fn long(s: &[u8]) -> u64 {
    let n = s.len();
    let mut x = f64(s, n - 40);
    let mut y = f64(s, n - 16).wrapping_add(f64(s, n - 56));
    let mut z = h16(f64(s, n - 48).wrapping_add(n as u64), f64(s, n - 24), MUL);
    let mut v = weak(s, n - 64, n as u64, z);
    let mut w = weak(s, n - 32, y.wrapping_add(K1), x);
    x = x.wrapping_mul(K1).wrapping_add(f64(s, 0));
    let mut i = 0;
    for _ in 0..(n - 1) / 64 {
        x = x.wrapping_add(y).wrapping_add(v.0).wrapping_add(f64(s, i + 8)).rotate_right(37).wrapping_mul(K1);
        y = y.wrapping_add(v.1).wrapping_add(f64(s, i + 48)).rotate_right(42).wrapping_mul(K1);
        x ^= w.1;
        y = y.wrapping_add(v.0).wrapping_add(f64(s, i + 40));
        z = z.wrapping_add(w.0).rotate_right(33).wrapping_mul(K1);
        v = weak(s, i, v.1.wrapping_mul(K1), x.wrapping_add(w.0));
        w = weak(s, i + 32, z.wrapping_add(w.1), y.wrapping_add(f64(s, i + 16)));
        std::mem::swap(&mut z, &mut x);
        i += 64;
    }
    h16(h16(v.0, w.0, MUL).wrapping_add(smix(y).wrapping_mul(K1)).wrapping_add(z), h16(v.1, w.1, MUL).wrapping_add(x), MUL)
}
