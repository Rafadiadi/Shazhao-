//! Trains the neural evaluation on positions from `selfplay`:
//!   train engine/net.bin <epochs> <threads> data1.bin [data2.bin ...]
use shazhao_engine::{net::*, play::Random};
use std::{fs::File, io::{Read, Seek, SeekFrom}, thread, time::Instant};

const BATCH: usize = 16384;
/// Positions read in one go, and how many such pieces are mixed together.
const PIECE: usize = 8192;
const POOL: usize = 2048;
const INPUTS: usize = 768 * HIDDEN;
const OUT: usize = INPUTS + HIDDEN;
const BIAS: usize = OUT + BUCKETS * 2 * HIDDEN;
const ALL: usize = BIAS + BUCKETS;
/// Share of the game result in the target; the rest is the search score.
const RESULT: f32 = 0.3;

fn sigmoid(x: f32) -> f32 { 1.0 / (1.0 + (-x).exp()) }

/// Adds the gradient of every record to `g` and returns the summed loss.
#[target_feature(enable = "avx2,fma")]
unsafe fn learn(w: &[f32], g: &mut [f32], records: &[Record], back: bool) -> f64 {
    let (mut total, mut idx) = (0.0, [[0u16; 32]; 2]);
    let mut h = [[0f32; HIDDEN]; 2];
    let mut d = [0f32; HIDDEN];
    for r in records {
        let n = r.inputs(&mut idx);
        let b = (n - 1) / 4;
        for k in 0..2 {
            h[k].copy_from_slice(&w[INPUTS..INPUTS + HIDDEN]);
            for &i in &idx[k][..n] { let row: &[f32; HIDDEN] = w[i as usize * HIDDEN..][..HIDDEN].try_into().unwrap(); for j in 0..HIDDEN { h[k][j] += row[j]; } }
        }
        let mut y = w[BIAS + b];
        for k in 0..2 {
            let row: &[f32; HIDDEN] = w[OUT + (b * 2 + k) * HIDDEN..][..HIDDEN].try_into().unwrap();
            let mut sums = [0f32; 8];
            for j in 0..HIDDEN { let v = h[k][j].clamp(0.0, 1.0); sums[j % 8] += v * v * row[j]; }
            y += sums.iter().sum::<f32>();
        }
        let sign = if r.side == 0 { 1.0 } else { -1.0 };
        let result = if r.side == 0 { r.result as f32 } else { 2.0 - r.result as f32 } / 2.0;
        let target = RESULT * result + (1.0 - RESULT) * sigmoid(sign * r.score as f32 / SCALE as f32);
        let q = sigmoid(y);
        total += ((q - target) * (q - target)) as f64;
        if !back { continue; }
        let e = 2.0 * (q - target) * q * (1.0 - q);
        g[BIAS + b] += e;
        for k in 0..2 {
            let row: &[f32; HIDDEN] = w[OUT + (b * 2 + k) * HIDDEN..][..HIDDEN].try_into().unwrap();
            let grow: &mut [f32; HIDDEN] = (&mut g[OUT + (b * 2 + k) * HIDDEN..][..HIDDEN]).try_into().unwrap();
            for j in 0..HIDDEN {
                let v = h[k][j].clamp(0.0, 1.0);
                grow[j] += e * v * v;
                d[j] = if h[k][j] > 0.0 && h[k][j] < 1.0 { e * 2.0 * v * row[j] } else { 0.0 };
            }
            for &i in idx[k][..n].iter().chain([&768]) { let grow: &mut [f32; HIDDEN] = (&mut g[i as usize * HIDDEN..][..HIDDEN]).try_into().unwrap(); for j in 0..HIDDEN { grow[j] += d[j]; } }
        }
    }
    total
}

#[target_feature(enable = "avx2,fma")]
unsafe fn step(w: &mut [f32], m: &mut [f32], v: &mut [f32], g: &[f32], rate: f32, limit: f32) {
    for i in 0..w.len() {
        m[i] = 0.9 * m[i] + 0.1 * g[i];
        v[i] = 0.999 * v[i] + 0.001 * g[i] * g[i];
        w[i] = (w[i] - rate * m[i] / (v[i].sqrt() + 1e-8)).clamp(-limit, limit);
    }
}

fn save(w: &[f32], path: &str) {
    let mut out = Vec::with_capacity(SIZE);
    for x in &w[..OUT] { out.extend(((x * QA as f32).round() as i16).to_le_bytes()); }
    for x in &w[OUT..BIAS] { out.extend(((x * QB as f32).round() as i16).to_le_bytes()); }
    for x in &w[BIAS..] { out.extend(((x * (QA * QB) as f32).round() as i32).to_le_bytes()); }
    assert!(out.len() == SIZE && parse(&out).is_some());
    std::fs::write(path, out).unwrap();
}

/// Appends `n` records of `file`, starting at record `at`.
fn read(file: &mut File, at: usize, n: usize, data: &mut Vec<Record>) {
    let old = data.len();
    data.reserve(n);
    file.seek(SeekFrom::Start(at as u64 * 32)).unwrap();
    // Record is plain data without invalid bit patterns.
    unsafe { file.read_exact(std::slice::from_raw_parts_mut(data.as_mut_ptr().add(old) as *mut u8, n * 32)).unwrap(); data.set_len(old + n); }
}

fn shuffle<T>(items: &mut [T], random: &mut Random) {
    for i in (1..items.len()).rev() { items.swap(i, (random.next() * (i + 1) as f64) as usize); }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (epochs, threads): (usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let mut random = Random(7);
    let mut files: Vec<File> = a[4..].iter().map(|f| File::open(f).unwrap()).collect();
    let sizes: Vec<usize> = files.iter().map(|f| f.metadata().unwrap().len() as usize / 32).collect();
    // The last positions are whole games the network never sees.
    let last = sizes.len() - 1;
    let keep = (sizes.iter().sum::<usize>() / 50).min(400_000).min(sizes[last] / 2);
    let mut held = Vec::new();
    read(&mut files[last], sizes[last] - keep, keep, &mut held);
    // Every epoch reads the pieces in a new order, POOL at a time, and mixes
    // each pool, so memory use does not grow with the data.
    let mut pieces: Vec<(usize, usize)> = sizes.iter().enumerate().flat_map(|(f, &n)| { let n = if f == last { n - keep } else { n }; (0..n / PIECE).map(move |i| (f, i * PIECE)) }).collect();
    assert!(!pieces.is_empty(), "too little data");
    let batches: usize = pieces.chunks(POOL).map(|c| c.len() * PIECE / BATCH).sum();
    println!("{} positions, {} held back", batches * BATCH, held.len());
    let mut w: Vec<f32> = (0..ALL).map(|i| if i >= BIAS || (INPUTS..OUT).contains(&i) { 0.0 } else if i < INPUTS { (random.next() as f32 - 0.5) * 0.12 } else { (random.next() as f32 - 0.5) * 0.1 }).collect();
    let (mut m, mut v) = (vec![0f32; ALL], vec![0f32; ALL]);
    let mut grads: Vec<Vec<f32>> = (0..threads).map(|_| vec![0f32; ALL]).collect();
    let start = Instant::now();
    let mut data: Vec<Record> = Vec::with_capacity(POOL.min(pieces.len()) * PIECE);
    let mut count = 0;
    for epoch in 1..=epochs {
        let mut total = 0.0;
        shuffle(&mut pieces, &mut random);
        for pool in pieces.chunks(POOL) {
            data.clear();
            for &(f, at) in pool { read(&mut files[f], at, PIECE, &mut data); }
            shuffle(&mut data, &mut random);
        for batch in data.chunks_exact(BATCH) {
            count += 1;
            let part = BATCH.div_ceil(threads);
            total += thread::scope(|s| { let w = &w; let jobs: Vec<_> = grads.iter_mut().zip(batch.chunks(part)).map(|(g, r)| s.spawn(move || { g.fill(0.0); unsafe { learn(w, g, r, true) } })).collect(); jobs.into_iter().map(|j| j.join().unwrap()).sum::<f64>() });
            // The learning rate falls along a half cosine.
            let done = count as f32 / (epochs * batches) as f32;
            let rate = 0.001 * (0.01 + 0.99 * 0.5 * (1.0 + (done * std::f32::consts::PI).cos()));
            // Early steps are corrected for the empty averages.
            let rate = rate * (1.0 - 0.999f32.powi(count as i32)).sqrt() / (1.0 - 0.9f32.powi(count as i32));
            let (first, rest) = grads.split_at_mut(1);
            let g = &mut first[0];
            for other in rest { for (x, y) in g.iter_mut().zip(other.iter()) { *x += y; } }
            for x in g.iter_mut() { *x /= BATCH as f32; }
            unsafe { step(&mut w, &mut m, &mut v, g, rate, 1.98); }
        }
        }
        let check: f64 = thread::scope(|s| { let w = &w; let jobs: Vec<_> = held.chunks(held.len().div_ceil(threads)).map(|r| s.spawn(move || unsafe { learn(w, &mut [], r, false) })).collect(); jobs.into_iter().map(|j| j.join().unwrap()).sum() });
        println!("epoch {epoch}: {:.6} / {:.6}  {:.0} s", total / (batches * BATCH) as f64, check / held.len() as f64, start.elapsed().as_secs_f64());
        save(&w, &a[1]);
    }
}
