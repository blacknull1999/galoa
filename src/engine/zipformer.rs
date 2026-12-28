//! Kiểu mô hình thứ hai của TinyASR (Anh, Nga, Trung, Pháp…): Zipformer. Viết lại theo icefall của k2-fsa (Apache-2.0).
use super::*;

const LAG: usize = 2 * MAX_T - 1;
const PE: usize = 48;
const QK: usize = 32;
const POS: usize = 4;
struct Conv { inp: Mat, /** Phần chỉ nhìn lại, rồi phần nhìn hai phía; mỗi khung một hàng `d` số. */ back: Vec<f32>, both: Vec<f32>, bias: Vec<f32>, edge: Vec<f32>, k: usize, out: Mat }
struct Layer { heads: usize, qkp: Mat, rel: Vec<f32>, attn: [[Mat; 2]; 2], ff: [[Mat; 2]; 3], gate: [Mat; 2], conv: [Conv; 2], mid: Vec<f32>, skip: Vec<f32>, norm: (f32, Vec<f32>) }
struct Stack { dim: usize, /** Trọng số gộp khung và tỉ lệ trộn lại, nếu tầng này chạy thưa hơn. */ down: Option<(Vec<f32>, Vec<f32>)>, layers: Vec<Layer> }
pub struct Net { front: Front, first: (f32, Vec<f32>), lang: Vec<f32>, stacks: Vec<Stack>, last: Vec<f32>, emb: Vec<f32>, conv: Vec<f32>, tag: Vec<f32>, lstm: Option<([Mat; 2], Mat, f32)>, proj: Mat }

fn soft(y: f32) -> f32 { y.max(0.0) + ln1(exp(-y.abs())) }
pub fn left(x: &mut [f32]) { fast(|| for v in x { *v = soft(*v - 4.0) - 0.08 * *v - 0.035 }) }
pub fn right(x: &mut [f32]) { fast(|| for v in x { *v = soft(*v - 1.0) - 0.08 * *v - 0.313_261_7 }) }
fn norm(x: &mut [f32], (s, b): &(f32, Vec<f32>)) { fast(|| for r in x.chunks_exact_mut(b.len()) { let m = r.iter().zip(b).map(|(x, b)| (x - b) * (x - b)).sum::<f32>() / b.len() as f32; let m = s / m.max(1e-12).sqrt(); for v in r { *v *= m } }) }
/// Trộn: `x = a + (x - a) * s`.
fn blend(x: &mut [f32], a: &[f32], s: &[f32]) { fast(|| for (x, a) in x.chunks_exact_mut(s.len()).zip(a.chunks_exact(s.len())) { for ((x, a), s) in x.iter_mut().zip(a).zip(s) { *x = a + (*x - a) * s } }) }
/// Vị trí tương đối, 48 số cho mỗi khoảng cách.
fn places() -> Mat {
    let (c, l) = ((PE as f32).sqrt(), PE as f32 / std::f32::consts::TAU);
    Mat::new(LAG, PE, vec![], |o, i| {
        if i == PE - 1 { return 1.0 }
        let x = o as f32 - (MAX_T - 1) as f32;
        let a = (c * x.signum() * ((x.abs() + c).ln() - c.ln()) / l).atan() * (i / 2 + 1) as f32;
        if x == 0.0 { (i % 2 == 0) as u8 as f32 } else if i % 2 == 0 { a.cos() } else { a.sin() }
    })
}
/// Gộp `w.len()` khung thành một; thiếu thì lặp khung cuối.
fn pool(x: &[f32], d: usize, w: &[f32]) -> Vec<f32> {
    let t = x.len() / d;
    let mut o = vec![0f32; t.div_ceil(w.len()) * d];
    for (i, o) in o.chunks_exact_mut(d).enumerate() { for (j, k) in w.iter().enumerate() { let r = (i * w.len() + j).min(t - 1) * d; for (o, x) in o.iter_mut().zip(&x[r..r + d]) { *o += k * x } } }
    o
}
fn sized(b: &Bin, k: &str) -> usize { b.0.get(&format!("{k}.weight")).map_or(0, |r| r.dims[0]) }
fn pair(b: &mut Bin, k: &str, d: usize, back: usize) -> Res<[Mat; 2]> { let h = sized(b, &format!("{k}.in_proj")); Ok([b.mat(&format!("{k}.in_proj"), h, d)?, b.mat(&format!("{k}.out_proj"), d, h / back)?]) }
/// Một ma trận `d` hàng `k` cột, xếp lại thành `k` hàng `d` cột.
fn turn(w: &[f32], d: usize, k: usize) -> Vec<f32> { (0..d * k).map(|i| w[i % d * k + i / d]).collect() }

impl Net {
    pub fn load(b: &mut Bin, m: &Meta, at: usize) -> Res<Net> {
        let basis = places();
        let mut stacks = vec![];
        for s in 0..m.num("n_stacks") {
            let g = |k: &str| m.num(&format!("{k}.{s}"));
            let (dim, every, heads, k) = (g("encoder_dim"), g("downsampling_factor"), g("num_heads"), g("cnn_module_kernel"));
            if g("query_head_dim") != QK || g("pos_head_dim") != POS || k % 2 == 0 { return Err("BAD_FILE".into()) }
            let e = format!("encoder.encoders.{s}");
            let down = if every > 1 { let mut w = b.vec(&format!("{e}.downsample.bias"), every)?; softmax(&mut w); Some((w, b.vec(&format!("{e}.out_combiner.bypass_scale"), dim)?)) } else { None };
            let mut layers = vec![];
            for l in 0..g("num_encoder_layers") {
                let p = format!("{e}{}.layers.{l}", if every > 1 { ".encoder" } else { "" });
                let rel = b.vec(&format!("{p}.self_attn_weights.linear_pos.weight"), heads * POS * PE)?;
                let mut conv = |n: usize| -> Res<Conv> {
                    let c = format!("{p}.conv_module{n}");
                    let q = format!("{c}.depthwise_conv");
                    let (mut bias, two) = (b.vec(&format!("{q}.causal_conv.bias"), dim)?, b.vec(&format!("{q}.chunkwise_conv.bias"), dim)?);
                    bias.extend(two);
                    let edge = b.vec(&format!("{q}.chunkwise_conv_scale"), 2 * dim * k)?;
                    Ok(Conv { inp: b.mat(&format!("{c}.in_proj"), 2 * dim, dim)?, back: turn(&b.vec(&format!("{q}.causal_conv.weight"), dim * k.div_ceil(2))?, dim, k.div_ceil(2)), both: turn(&b.vec(&format!("{q}.chunkwise_conv.weight"), dim * k)?, dim, k), bias, edge: [turn(&edge[..dim * k], dim, k), turn(&edge[dim * k..], dim, k)].concat(), k, out: b.mat(&format!("{c}.out_proj"), dim, dim)? })
                };
                let conv = [conv(1)?, conv(2)?];
                layers.push(Layer {
                    heads, conv, qkp: b.mat(&format!("{p}.self_attn_weights.in_proj"), heads * (2 * QK + POS), dim)?, rel: basis.mul(&rel, heads * POS),
                    attn: [pair(b, &format!("{p}.self_attn1"), dim, 1)?, pair(b, &format!("{p}.self_attn2"), dim, 1)?],
                    ff: [pair(b, &format!("{p}.feed_forward1"), dim, 1)?, pair(b, &format!("{p}.feed_forward2"), dim, 1)?, pair(b, &format!("{p}.feed_forward3"), dim, 1)?],
                    gate: pair(b, &format!("{p}.nonlin_attention"), dim, 3)?,
                    mid: b.vec(&format!("{p}.bypass_mid.bypass_scale"), dim)?, skip: b.vec(&format!("{p}.bypass.bypass_scale"), dim)?,
                    norm: (b.one(&format!("{p}.norm.log_scale"))?.exp(), b.vec(&format!("{p}.norm.bias"), dim)?),
                });
            }
            stacks.push(Stack { dim, down, layers });
        }
        let d = stacks.first().ok_or("BAD_FILE")?.dim;
        let mut last = b.vec("encoder.downsample_output.bias", 2)?;
        softmax(&mut last);
        let words = b.0.get("decoder.embedding.weight").map_or(0, |r| r.dims[0]);
        let lstm = if b.0.contains_key("decoder.lstm_proj.weight") {
            Some(([b.gate("ih")?, b.gate("hh")?], b.mat_by("decoder.lstm_proj", DD, DD, false, |i| i)?, b.one("decoder.lstm_gate_m.g")?))
        } else { None };
        Ok(Net {
            front: Front::load(b, [("conv.0", 8), ("conv.4", 32), ("conv.7", C3)], d, [right, left])?, first: (b.one("encoder_embed.out_norm.log_scale")?.exp(), b.vec("encoder_embed.out_norm.bias", d)?),
            lang: b.row("lang_embed.weight", at, d)?, stacks, last, emb: b.vec("decoder.embedding.weight", words * DD)?, conv: b.vec("decoder.conv.weight", DD * 8)?, tag: b.row("lang_dec.weight", at, DD).unwrap_or(vec![0.0; DD]), lstm, proj: b.mat("joiner.decoder_proj", DD, DD)?,
        })
    }
    pub fn encode(&self, f: &[f32], t: usize) -> (Vec<f32>, usize) {
        let (mut x, t) = self.front.run(f, t);
        norm(&mut x, &self.first);
        for r in x.chunks_exact_mut(self.lang.len()) { add(r, &self.lang) }
        let (mut d, mut all) = (self.lang.len(), vec![0f32; t * DD]);
        for s in &self.stacks {
            // Đổi số kênh: cắt bớt hoặc thêm số 0.
            if s.dim != d { let mut y = vec![0f32; t * s.dim]; for (y, x) in y.chunks_exact_mut(s.dim).zip(x.chunks_exact(d)) { let n = d.min(s.dim); y[..n].copy_from_slice(&x[..n]) } (x, d) = (y, s.dim) }
            s.run(&mut x, t);
            // Mỗi kênh lấy từ tầng sau cùng còn có nó.
            for (a, x) in all.chunks_exact_mut(DD).zip(x.chunks_exact(d)) { a[..d].copy_from_slice(x) }
        }
        let e = pool(&all, DD, &self.last);
        let n = e.len() / DD;
        (e, n)
    }
    /// Đưa mảnh chữ mới nhất vào; trả về trạng thái để ghép với tiếng.
    pub fn step(&self, past: &[usize], mem: &mut Vec<f32>) -> Vec<f32> {
        let mut h = vec![0f32; DD];
        for k in 0..2 { let e = &self.emb[past[past.len() - 2 + k] * DD..][..DD]; for o in 0..DD { for i in 0..4 { h[o] += self.conv[(o * 4 + i) * 2 + k] * e[o / 4 * 4 + i] } } }
        for v in &mut h { *v = v.max(0.0) }
        if let Some(([ih, hh], out, g)) = &self.lstm {
            mem.resize(2 * DD, 0.0);
            let mut z = ih.mul(&self.emb[past[past.len() - 1] * DD..][..DD], 1);
            add(&mut z, &hh.mul(&mem[..DD], 1));
            for j in 0..DD { let c = sigmoid(z[DD + j]) * mem[DD + j] + sigmoid(z[j]) * tanh(z[2 * DD + j]); mem[DD + j] = c; mem[j] = sigmoid(z[3 * DD + j]) * tanh(c) }
            for (h, r) in h.iter_mut().zip(out.mul(&mem[..DD], 1)) { *h += g * r }
        }
        add(&mut h, &self.tag);
        self.proj.mul(&h, 1)
    }
}
impl Stack {
    fn run(&self, x: &mut [f32], t: usize) {
        let Some((w, s)) = &self.down else { for l in &self.layers { l.run(x, t) } return };
        let mut y = pool(x, self.dim, w);
        let n = y.len() / self.dim;
        for l in &self.layers { l.run(&mut y, n) }
        for (i, x) in x.chunks_exact_mut(self.dim).enumerate() { let y = &y[i / w.len() * self.dim..]; for ((x, y), s) in x.iter_mut().zip(y).zip(s) { *x += (y - *x) * s } }
    }
}
/// Trộn các khung của `v` (mỗi khung `heads` phần) theo trọng số chú ý.
fn mix(w: &[f32], v: &[f32], t: usize, heads: usize) -> Vec<f32> {
    let (d, mut y) = (v.len() / t, vec![0f32; v.len()]);
    let (n, o) = (d / heads, Out(y.as_mut_ptr()));
    par(heads, true, &|h| { let r = Mat::new(n, t, vec![], |o, i| v[i * d + h * n + o]).mul(&w[h * t * t..(h + 1) * t * t], t); for (i, r) in r.chunks_exact(n).enumerate() { unsafe { o.at(i * d + h * n, n) }.copy_from_slice(r) } });
    y
}
fn feed([a, b]: &[Mat; 2], x: &[f32], t: usize) -> Vec<f32> { let mut h = a.mul(x, t); left(&mut h); b.mul(&h, t) }
impl Conv {
    fn run(&self, x: &[f32], t: usize) -> Vec<f32> {
        let (d, k, half) = (self.out.n, self.k, self.k / 2);
        let mut z = self.inp.mul(x, t);
        fast(|| for z in z.chunks_exact_mut(2 * d) { let (a, g) = z.split_at_mut(d); for (a, g) in a.iter_mut().zip(g) { *a *= sigmoid(*g) } });
        let mut h = vec![0f32; t * d];
        let o = Out(h.as_mut_ptr());
        par(t.div_ceil(16), true, &|b| fast(|| for i in b * 16..t.min(b * 16 + 16) {
            let (y, mut two) = (unsafe { o.at(i * d, d) }, self.bias[d..].to_vec());
            let sum = |o: &mut [f32], w: &[f32], j: usize| for ((o, w), x) in o.iter_mut().zip(w).zip(&z[j * 2 * d..j * 2 * d + d]) { *o += w * x };
            y.copy_from_slice(&self.bias[..d]);
            for q in half.saturating_sub(i)..=half { sum(y, &self.back[q * d..(q + 1) * d], i + q - half) }
            for q in half.saturating_sub(i)..k.min(t + half - i) { sum(&mut two, &self.both[q * d..(q + 1) * d], i + q - half) }
            // Hai đầu đoạn có hệ số bù riêng.
            for c in 0..d { let mut s = 1.0; if i < k { s += self.edge[i * d + c] } if i + k >= t { s += self.edge[(k + i + k - t) * d + c] } y[c] += two[c] * s }
        }));
        right(&mut h);
        self.out.mul(&h, t)
    }
}
impl Layer {
    fn look(&self, x: &[f32], t: usize) -> Vec<f32> {
        let (z, w, hs) = (self.qkp.mul(x, t), self.qkp.n, self.heads);
        let mut a = vec![0f32; hs * t * t];
        let o = Out(a.as_mut_ptr());
        par(hs, true, &|h| {
            let q: Vec<f32> = z.chunks_exact(w).flat_map(|r| &r[h * QK..(h + 1) * QK]).copied().collect();
            let mut s = Mat::new(t, QK, vec![], |o, i| z[o * w + (hs + h) * QK + i]).mul(&q, t);
            for (i, s) in s.chunks_exact_mut(t).enumerate() {
                fast(|| for p in 0..POS { let (g, l) = (z[i * w + 2 * hs * QK + h * POS + p], (h * POS + p) * LAG + MAX_T - 1 - i); for (s, r) in s.iter_mut().zip(&self.rel[l..l + t]) { *s += g * r } });
                softmax(s);
            }
            unsafe { o.at(h * t * t, t * t) }.copy_from_slice(&s);
        });
        a
    }
    fn run(&self, x: &mut [f32], t: usize) {
        let (old, w) = (x.to_vec(), self.look(x, t));
        let see = |n: usize, x: &[f32]| { let [a, b] = &self.attn[n]; b.mul(&mix(&w, &a.mul(x, t), t, self.heads), t) };
        add(x, &feed(&self.ff[0], x, t));
        let [a, b] = &self.gate;
        let (z, n) = (a.mul(x, t), a.n / 3);
        let v: Vec<f32> = z.chunks_exact(3 * n).flat_map(|z| (0..n).map(|c| tanh(z[c]) * z[n + c])).collect();
        let mut v = mix(&w[..t * t], &v, t, 1);
        for (v, z) in v.chunks_exact_mut(n).zip(z.chunks_exact(3 * n)) { for (v, y) in v.iter_mut().zip(&z[2 * n..]) { *v *= y } }
        add(x, &b.mul(&v, t));
        add(x, &see(0, x));
        add(x, &self.conv[0].run(x, t));
        add(x, &feed(&self.ff[1], x, t));
        blend(x, &old, &self.mid);
        add(x, &see(1, x));
        add(x, &self.conv[1].run(x, t));
        add(x, &feed(&self.ff[2], x, t));
        norm(x, &self.norm);
        blend(x, &old, &self.skip);
    }
}
