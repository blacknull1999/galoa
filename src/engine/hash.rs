//! SHA-256, để kiểm tệp tải về. Nạp dần được nên tệp lớn không phải nằm hết trong RAM.
pub struct Sha { h: Vec<u32>, k: Vec<u32>, rest: Vec<u8>, len: u64 }
impl Sha {
    pub fn new() -> Sha {
        // Hằng số là phần lẻ của căn bậc hai và bậc ba các số nguyên tố đầu tiên, tính bằng số nguyên cho chính xác.
        let primes = (2u32..).filter(|n| (2..*n).take_while(|d| d * d <= *n).all(|d| n % d != 0));
        let root = |n: u32, k: u32| { let (mut lo, mut hi) = (0u128, 1u128 << 37); while hi - lo > 1 { let m = (lo + hi) / 2; if m.pow(k) <= (n as u128) << (32 * k) { lo = m } else { hi = m } } lo as u32 };
        Sha { k: primes.clone().take(64).map(|p| root(p, 3)).collect(), h: primes.take(8).map(|p| root(p, 2)).collect(), rest: vec![], len: 0 }
    }
    pub fn add(&mut self, b: &[u8]) {
        self.len += b.len() as u64;
        let need = (64 - self.rest.len()) % 64;
        let (first, b) = b.split_at(if self.rest.is_empty() { 0 } else { need.min(b.len()) });
        self.rest.extend_from_slice(first);
        if self.rest.len() == 64 { let r = std::mem::take(&mut self.rest); self.block(&r) }
        let mut it = b.chunks_exact(64);
        for c in it.by_ref() { self.block(c) }
        self.rest.extend_from_slice(it.remainder());
    }
    pub fn end(mut self) -> [u8; 32] {
        let bits = self.len * 8;
        let mut end = std::mem::take(&mut self.rest);
        end.push(0x80);
        while end.len() % 64 != 56 { end.push(0) }
        end.extend(bits.to_be_bytes());
        for c in end.chunks_exact(64) { self.block(c) }
        let mut o = [0; 32];
        for (o, h) in o.chunks_exact_mut(4).zip(self.h) { o.copy_from_slice(&h.to_be_bytes()) }
        o
    }
    fn block(&mut self, c: &[u8]) {
        let (h, k) = (&mut self.h, &self.k);
        let mut w = [0u32; 64];
        for (w, c) in w.iter_mut().zip(c.chunks_exact(4)) { *w = u32::from_be_bytes([c[0], c[1], c[2], c[3]]) }
        for i in 16..64 {
            let (a, b) = (w[i - 15], w[i - 2]);
            w[i] = w[i - 16].wrapping_add(a.rotate_right(7) ^ a.rotate_right(18) ^ a >> 3).wrapping_add(w[i - 7]).wrapping_add(b.rotate_right(17) ^ b.rotate_right(19) ^ b >> 10);
        }
        let mut v = [0u32; 8];
        v.copy_from_slice(h);
        for i in 0..64 {
            let [a, b, c, _, e, f, g, x] = v;
            let t = x.wrapping_add(e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25)).wrapping_add(e & f ^ !e & g).wrapping_add(k[i]).wrapping_add(w[i]);
            let u = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22)).wrapping_add(a & b ^ a & c ^ b & c);
            v.rotate_right(1);
            v[4] = v[4].wrapping_add(t);
            v[0] = t.wrapping_add(u);
        }
        for (h, v) in h.iter_mut().zip(v) { *h = h.wrapping_add(v) }
    }
}
pub fn sha256(b: &[u8]) -> [u8; 32] { let mut s = Sha::new(); s.add(b); s.end() }
#[cfg(test)]
mod tests { use super::*;
    #[test] fn pieces_make_the_whole() {
        let hex = |b: [u8; 32]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        assert_eq!(hex(sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let b: Vec<u8> = (0..1000u32).map(|i| i as u8).collect();
        for n in [1, 63, 64, 65, 300] { let mut s = Sha::new(); for c in b.chunks(n) { s.add(c) } assert_eq!(s.end(), sha256(&b), "{n}") }
    }
}
