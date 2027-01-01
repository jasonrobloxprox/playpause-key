//! Draws the two icons (on and off) and packs them with the manifest into a resource object,
//! so building needs nothing beyond Rust itself.
use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=app.manifest");
    let sizes = [16u32, 20, 24, 32, 48];
    let mut res: Vec<(u32, u32, Vec<u8>)> = Vec::new(); // type, id, data
    let mut groups = Vec::new();
    for (g, back) in [[203.0, 166.0, 247.0], [127.0, 132.0, 156.0]].into_iter().enumerate() {
        let mut group = vec![0, 0, 1, 0, sizes.len() as u8, 0];
        for &s in &sizes {
            let (dib, id) = (icon(s, back), res.len() as u32 + 1);
            group.extend([s as u8, s as u8, 0, 0, 1, 0, 32, 0]);
            group.extend((dib.len() as u32).to_le_bytes());
            group.extend((id as u16).to_le_bytes());
            res.push((3, id, dib));
        }
        groups.push((14, g as u32 + 1, group));
    }
    res.extend(groups);
    res.push((24, 1, fs::read("app.manifest").unwrap()));
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("resources.o");
    fs::write(&out, coff(&res)).unwrap();
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

/// A keycap with a play triangle and a pause bar, smoothed by sampling each pixel 64 times.
fn icon(n: u32, back: [f32; 3]) -> Vec<u8> {
    let colour = |x: f32, y: f32| -> Option<[f32; 3]> {
        let (dx, dy) = ((0.24 - x).max(x - 0.76).max(0.0), (0.24 - y).max(y - 0.76).max(0.0));
        if dx * dx + dy * dy > 0.22 * 0.22 { return None }
        let play = x >= 0.22 && (y - 0.5).abs() <= 0.25 * (1.0 - (x - 0.22) / 0.36);
        let pause = (y - 0.5).abs() <= 0.25 && x >= 0.66 && x <= 0.78;
        Some(if play || pause { [17.0, 17.0, 27.0] } else { back })
    };
    let mut d = Vec::new();
    for v in [40, n, n * 2] { d.extend(v.to_le_bytes()) }
    d.extend([1, 0, 32, 0]);
    d.extend([0; 24]);
    for y in (0..n).rev() {
        for x in 0..n {
            let (mut c, mut hits) = ([0f32; 3], 0f32);
            for k in 0..64 {
                let at = |p: u32, k: u32| (p as f32 + (k as f32 + 0.5) / 8.0) / n as f32;
                if let Some(p) = colour(at(x, k % 8), at(y, k / 8)) { for i in 0..3 { c[i] += p[i] } hits += 1.0 }
            }
            let h = hits.max(1.0);
            d.extend([(c[2] / h) as u8, (c[1] / h) as u8, (c[0] / h) as u8, (hits * 255.0 / 64.0) as u8]);
        }
    }
    d.extend(vec![0; (n.div_ceil(32) * 4 * n) as usize]);
    d
}

/// Minimal COFF object with one `.rsrc` section: type, then ID, then language.
fn coff(res: &[(u32, u32, Vec<u8>)]) -> Vec<u8> {
    let mut types: Vec<u32> = res.iter().map(|r| r.0).collect();
    types.dedup();
    let n = res.len() as u32;
    let dir = |count: u32| { let mut d = vec![0u8; 14]; d.extend((count as u16).to_le_bytes()); d };
    let (l2, l3) = (16 + 8 * types.len() as u32, 16 + 8 * types.len() as u32 + 16 * types.len() as u32 + 8 * n);
    let (entries, data) = (l3 + 24 * n, l3 + 24 * n + 16 * n);
    let mut s = dir(types.len() as u32);
    let mut at = l2;
    for t in &types { s.extend(t.to_le_bytes()); s.extend((at | 1 << 31).to_le_bytes()); at += 16 + 8 * res.iter().filter(|r| r.0 == *t).count() as u32 }
    let mut k = 0;
    for t in &types {
        let of: Vec<_> = res.iter().filter(|r| r.0 == *t).collect();
        s.extend(dir(of.len() as u32));
        for r in of { s.extend(r.1.to_le_bytes()); s.extend((l3 + 24 * k | 1 << 31).to_le_bytes()); k += 1 }
    }
    for i in 0..n { s.extend(dir(1)); s.extend(1033u32.to_le_bytes()); s.extend((entries + 16 * i).to_le_bytes()) }
    let mut off = data;
    for r in res { for v in [off, r.2.len() as u32, 0, 0] { s.extend(v.to_le_bytes()) } off += (r.2.len() as u32).next_multiple_of(8) }
    for r in res { s.extend(&r.2); while s.len() % 8 != 0 { s.push(0) } }
    // Offsets above assume the data area is 8-aligned relative to the section start.
    assert_eq!(data % 8, 0);
    let (raw, rel) = (60u32, 60 + s.len() as u32);
    let sym = rel + 10 * n;
    let mut o = Vec::new();
    o.extend(0x8664u16.to_le_bytes()); o.extend(1u16.to_le_bytes()); o.extend(0u32.to_le_bytes());
    o.extend(sym.to_le_bytes()); o.extend(1u32.to_le_bytes()); o.extend([0; 4]);
    o.extend(b".rsrc\0\0\0"); o.extend([0; 8]);
    for v in [s.len() as u32, raw, rel, 0] { o.extend(v.to_le_bytes()) }
    o.extend((n as u16).to_le_bytes()); o.extend(0u16.to_le_bytes()); o.extend(0x4030_0040u32.to_le_bytes());
    o.extend(&s);
    for i in 0..n { o.extend((entries + 16 * i).to_le_bytes()); o.extend(0u32.to_le_bytes()); o.extend(3u16.to_le_bytes()) }
    o.extend(b".rsrc\0\0\0"); o.extend(0u32.to_le_bytes()); o.extend(1u16.to_le_bytes()); o.extend([0, 0, 3, 0]);
    o.extend(4u32.to_le_bytes());
    o
}
