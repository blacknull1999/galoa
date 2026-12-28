//! Arithmetic in F_p with p = 2^61 - 1, and the random numbers of the whole engine.
//!
//! Every unknown carries a random element of this field that satisfies all equations known so far.
//! Two expressions are provably equal exactly when they agree there, up to a chance of 2^-61.

pub type Fe = u64;
pub const P: Fe = (1 << 61) - 1;

#[inline(always)]
pub fn add(a: Fe, b: Fe) -> Fe {
    let s = a + b;
    if s >= P { s - P } else { s }
}

#[inline(always)]
pub fn sub(a: Fe, b: Fe) -> Fe {
    if a >= b { a - b } else { a + P - b }
}

#[inline(always)]
pub fn neg(a: Fe) -> Fe {
    if a == 0 { 0 } else { P - a }
}

#[inline(always)]
pub fn mul(a: Fe, b: Fe) -> Fe {
    let t = a as u128 * b as u128;
    let r = (t as u64 & P) + (t >> 61) as u64;
    if r >= P { r - P } else { r }
}

pub fn inv(a: Fe) -> Fe {
    let (mut r, mut a, mut e) = (1, a, P - 2);
    while e > 0 {
        if e & 1 == 1 {
            r = mul(r, a);
        }
        a = mul(a, a);
        e >>= 1;
    }
    r
}

/// The image of an integer smaller than p.
#[inline(always)]
pub fn int(x: i64) -> Fe {
    if x >= 0 { x as Fe } else { P - x.unsigned_abs() }
}

/// c * a for the small coefficients that geometric equations have.
#[inline(always)]
pub fn scale(a: Fe, c: i32) -> Fe {
    match c {
        1 => a,
        -1 => neg(a),
        2 => add(a, a),
        -2 => neg(add(a, a)),
        _ => mul(a, int(c as i64)),
    }
}

/// The rational n/d with small |n|, d behind a field element: Euclid's algorithm, stopped half way.
pub fn to_frac(a: Fe) -> Option<(i64, i64)> {
    const BOUND: i64 = 1_000_000_000;
    let (mut r0, mut r1, mut t0, mut t1) = (P as i64, a as i64, 0i64, 1i64);
    while r1 > BOUND {
        let q = r0 / r1;
        (r0, r1) = (r1, r0 - q * r1);
        (t0, t1) = (t1, t0 - q * t1);
    }
    if t1 < 0 {
        r1 = -r1;
        t1 = -t1;
    }
    (t1 != 0 && t1 <= BOUND).then_some((r1, t1))
}

/// SplitMix64.
#[inline(always)]
pub fn mix(s: &mut u64) -> u64 {
    *s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *s;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn random(s: &mut u64) -> Fe {
    loop {
        let r = mix(s) >> 3;
        if r < P && r != 0 {
            return r;
        }
    }
}

/// A number below n.
#[inline(always)]
pub fn below(s: &mut u64, n: usize) -> usize {
    (mix(s) % n as u64) as usize
}

/// A number in [0, 1).
#[inline(always)]
pub fn unit(s: &mut u64) -> f64 {
    (mix(s) >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
}

/// The start of an independent random sequence for each (seed, kind, i).
pub fn stream(seed: u64, kind: u64, i: u64) -> u64 {
    let mut s = seed.wrapping_mul(0x2545_F491_4F6C_DD1D).wrapping_add(kind);
    s = mix(&mut s).wrapping_add(i.wrapping_mul(0xD6E8_FEB8_6659_FD93));
    mix(&mut s)
}
