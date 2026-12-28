//! Real numbers with 256 binary digits, about 77 decimal ones.
//!
//! A number is ±m · 2^exp with m in [1/2, 1), kept in four 64-bit words. Logarithms and angles are
//! read from a table of 512 steps and corrected by a short series.

use std::cmp::Ordering;
use std::ops::{Add, Mul, Neg, Sub};
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug)]
pub struct Real {
    /// the lowest word first; the highest bit is set, or all are zero
    m: [u64; 4],
    exp: i32,
    neg: bool,
}

pub const ZERO: Real = Real { m: [0; 4], exp: 0, neg: false };

fn shift_right(m: &[u64; 4], by: u32) -> [u64; 4] {
    let (words, bits) = ((by / 64) as usize, by % 64);
    let mut out = [0; 4];
    for i in 0..4 - words.min(4) {
        out[i] = m[i + words] >> bits;
        if bits > 0 && i + words < 3 {
            out[i] |= m[i + words + 1] << (64 - bits);
        }
    }
    out
}

fn shift_left(m: &[u64; 4], by: u32) -> [u64; 4] {
    let (words, bits) = ((by / 64) as usize, by % 64);
    let mut out = [0; 4];
    for i in words..4 {
        out[i] = m[i - words] << bits;
        if bits > 0 && i > words {
            out[i] |= m[i - words - 1] >> (64 - bits);
        }
    }
    out
}

impl Real {
    fn is_zero(&self) -> bool {
        self.m[3] == 0
    }

    /// m · 2^exp, with leading zeros removed.
    fn normal(m: [u64; 4], exp: i32, neg: bool) -> Real {
        let zeros = match m.iter().rposition(|&w| w != 0) {
            None => return ZERO,
            Some(i) => (3 - i as u32) * 64 + m[i].leading_zeros(),
        };
        Real { m: shift_left(&m, zeros), exp: exp - zeros as i32, neg }
    }

    fn from_u128(x: u128, neg: bool) -> Real {
        Real::normal([0, 0, x as u64, (x >> 64) as u64], 128, neg)
    }

    pub fn ratio(p: i128, q: i128) -> Real {
        let whole = |x: i128| Real::from_u128(x.unsigned_abs(), x < 0);
        if q == 1 { whole(p) } else { whole(p) * whole(q).inverse() }
    }

    pub fn to_f64(self) -> f64 {
        let x = self.m[3] as f64 * 2f64.powi(self.exp.clamp(-900, 900) - 64);
        if self.neg { -x } else { x }
    }

    pub fn abs(self) -> Real {
        Real { neg: false, ..self }
    }

    pub fn half(self) -> Real {
        if self.is_zero() { self } else { Real { exp: self.exp - 1, ..self } }
    }

    fn cmp_abs(&self, other: &Real) -> Ordering {
        match (self.is_zero(), other.is_zero()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            _ => self.exp.cmp(&other.exp).then_with(|| self.m.iter().rev().cmp(other.m.iter().rev())),
        }
    }

    /// |self| < |other|
    pub fn below(self, other: Real) -> bool {
        self.cmp_abs(&other) == Ordering::Less
    }

    /// 1 / self by Newton's method, from sixteen digits; zero for zero.
    pub fn inverse(self) -> Real {
        if self.is_zero() {
            return ZERO;
        }
        let (exp, one) = (self.exp, Real { exp: 0, neg: false, ..self });
        let mut r = Real::from(1.0 / one.to_f64());
        for _ in 0..3 {
            r = r + r * (Real::from(1.0) - one * r);
        }
        Real { exp: r.exp - exp, neg: self.neg, ..r }
    }

    /// The square root and its inverse; zero for what is not positive.
    pub fn sqrt(self) -> (Real, Real) {
        if self.is_zero() || self.neg {
            return (ZERO, ZERO);
        }
        let half = self.exp.div_euclid(2);
        let x = Real { exp: self.exp - 2 * half, ..self };
        let mut r = Real::from(1.0 / x.to_f64().sqrt());
        for _ in 0..3 {
            r = r + (r * (Real::from(1.0) - x * r * r)).half();
        }
        let root = x * r;
        (Real { exp: root.exp + half, ..root }, Real { exp: r.exp - half, ..r })
    }

    /// The natural logarithm of a positive number.
    pub fn ln(self) -> Real {
        let t = &*TABLES;
        let m = Real { exp: 1, neg: false, ..self }; // 1 to 2
        let k = ((m.to_f64() - 1.0) * STEPS as f64).round() as usize;
        let c = Real::from(1.0 + k as f64 / STEPS as f64);
        let near = t.series((m - c) * (m + c).inverse(), false);
        let whole = t.ln[STEPS] * Real::from((self.exp - 1) as f64);
        whole + t.ln[k] + near + near
    }

    /// The direction of (x, y).
    pub fn atan2(y: Real, x: Real) -> Real {
        let t = &*TABLES;
        let steep = x.below(y);
        let (small, large) = if steep { (x.abs(), y.abs()) } else { (y.abs(), x.abs()) };
        if large.is_zero() {
            return ZERO;
        }
        let k = (small.to_f64() / large.to_f64() * STEPS as f64).round() as usize;
        let c = Real::from(k as f64 / STEPS as f64);
        let z = (small - c * large) * (large + c * small).inverse();
        let mut a = t.atan[k] + t.series(z, true);
        if steep {
            a = t.atan[STEPS] + t.atan[STEPS] - a;
        }
        if x.neg {
            a = pi() - a;
        }
        Real { neg: a.neg != y.neg, ..a }
    }
}

impl From<f64> for Real {
    fn from(x: f64) -> Real {
        let bits = x.abs().to_bits();
        let (e, f) = ((bits >> 52) as i32, bits & ((1 << 52) - 1));
        let (m, e) = if e == 0 { (f, 1) } else { (f | 1 << 52, e) };
        // x = m · 2^(e - 1075), and the word stands for m / 2^64
        Real::normal([0, 0, 0, m], e - 1075 + 64, x < 0.0)
    }
}

impl Neg for Real {
    type Output = Real;
    fn neg(self) -> Real {
        Real { neg: !self.neg && !self.is_zero(), ..self }
    }
}

impl Add for Real {
    type Output = Real;
    fn add(self, other: Real) -> Real {
        let (a, b) = if self.cmp_abs(&other).is_ge() { (self, other) } else { (other, self) };
        let far = a.exp.wrapping_sub(b.exp);
        if b.is_zero() || far >= 256 {
            return a;
        }
        let small = shift_right(&b.m, far as u32);
        let mut m = [0; 4];
        let mut carry = false;
        if a.neg == b.neg {
            for i in 0..4 {
                let (x, c) = a.m[i].overflowing_add(small[i]);
                let (x, d) = x.overflowing_add(carry as u64);
                (m[i], carry) = (x, c | d);
            }
            if !carry {
                return Real { m, ..a };
            }
            m = shift_right(&m, 1);
            m[3] |= 1 << 63;
            return Real { m, exp: a.exp + 1, neg: a.neg };
        }
        for i in 0..4 {
            let (x, c) = a.m[i].overflowing_sub(small[i]);
            let (x, d) = x.overflowing_sub(carry as u64);
            (m[i], carry) = (x, c | d);
        }
        Real::normal(m, a.exp, a.neg)
    }
}

impl Sub for Real {
    type Output = Real;
    fn sub(self, other: Real) -> Real {
        self + -other
    }
}

impl Mul for Real {
    type Output = Real;
    fn mul(self, other: Real) -> Real {
        if self.is_zero() || other.is_zero() {
            return ZERO;
        }
        // the lowest two of the eight words are left out: they are far below the last digit
        let mut w = [0u64; 8];
        for i in 0..4 {
            let mut carry = 0u128;
            for j in 2usize.saturating_sub(i)..4 {
                let x = self.m[i] as u128 * other.m[j] as u128 + w[i + j] as u128 + carry;
                w[i + j] = x as u64;
                carry = x >> 64;
            }
            w[i + 4] = carry as u64;
        }
        let mut m = [w[4], w[5], w[6], w[7]];
        let mut exp = self.exp + other.exp;
        if m[3] >> 63 == 0 {
            m = shift_left(&m, 1);
            m[0] |= w[3] >> 63;
            exp -= 1;
        }
        Real { m, exp, neg: self.neg != other.neg }
    }
}

const STEPS: usize = 512;

struct Tables {
    /// 1, 1/3, 1/5, ...
    odd: [Real; 14],
    /// ln(1 + k/STEPS)
    ln: Vec<Real>,
    /// atan(k/STEPS)
    atan: Vec<Real>,
}

impl Tables {
    /// atan z, or without the changes of sign artanh z, for |z| < 1/1000.
    fn series(&self, z: Real, signs: bool) -> Real {
        let q = if signs { -(z * z) } else { z * z };
        z * self.odd.iter().rev().fold(ZERO, |s, &c| c + q * s)
    }
}

static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    let odd = std::array::from_fn(|i| Real::ratio(1, 2 * i as i128 + 1));
    let mut t = Tables { odd, ln: vec![ZERO], atan: vec![ZERO] };
    let n = STEPS as i128;
    for k in 0..n {
        let up = t.series(Real::ratio(1, 2 * (n + k) + 1), false);
        t.ln.push(t.ln[k as usize] + up + up);
        let up = t.series(Real::ratio(n, n * n + k * (k + 1)), true);
        t.atan.push(t.atan[k as usize] + up);
    }
    t
});

pub fn pi() -> Real {
    let quarter = TABLES.atan[STEPS];
    Real { exp: quarter.exp + 2, ..quarter }
}
