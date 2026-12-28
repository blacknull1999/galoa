//! Systems of homogeneous linear equations over F_p, kept solved.
//!
//! The solution space is one random solution `x` and a basis of directions. A relation follows from
//! the equations exactly when it vanishes on `x`, which costs a few additions. An equation that
//! does not follow moves `x` and drops one direction. Rows are only as long as the space has
//! dimensions, which keeps a closed figure small.

use super::field::{self as fp, Fe};

/// The four systems: directions, logarithms of lengths, lengths, squared lengths.
pub const DIR: usize = 0;
pub const LOG: usize = 1;
pub const LEN: usize = 2;
pub const SQR: usize = 3;
pub const NSYS: usize = 4;

pub const MAXT: usize = 28;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Term {
    pub v: u16,
    pub c: i32,
}

/// sum of c * v = 0
#[derive(Clone, Copy)]
pub struct Rel {
    pub sys: u8,
    n: u8,
    t: [Term; MAXT],
}

impl Rel {
    pub fn new(sys: usize) -> Rel {
        Rel { sys: sys as u8, n: 0, t: [Term { v: 0, c: 0 }; MAXT] }
    }

    pub fn terms(&self) -> &[Term] {
        &self.t[..self.n as usize]
    }

    /// Adds c * v; v < 0 is the pair of a point with itself, which counts for nothing.
    pub fn put(&mut self, v: i16, c: i32) {
        if v < 0 || c == 0 {
            return;
        }
        let n = self.n as usize;
        if let Some(i) = self.t[..n].iter().position(|t| t.v == v as u16) {
            self.t[i].c += c;
            if self.t[i].c == 0 {
                self.t[i] = self.t[n - 1];
                self.n -= 1;
            }
            return;
        }
        self.t[n] = Term { v: v as u16, c };
        self.n += 1;
    }
}

#[derive(Default)]
pub struct System {
    pub nv: usize,
    pub nf: usize,
    stride: usize,
    pub x: Vec<Fe>,
    basis: Vec<Fe>,
    /// nonzero entries in each column
    nz: Vec<u32>,
    /// memory that `add` uses again and again
    gradient: Vec<Fe>,
    changed: Vec<u32>,
}

impl System {
    /// Known values, without any freedom.
    pub fn fixed(x: &[Fe]) -> System {
        System { nv: x.len(), x: x.to_vec(), ..System::default() }
    }

    #[inline(always)]
    fn row(&self, v: usize) -> &[Fe] {
        &self.basis[v * self.stride..][..self.nf]
    }

    /// Makes `to`, whose memory is used again, a copy with room for `nv` variables.
    pub fn copy_to(&self, nv: usize, to: &mut System) {
        let stride = self.nf + nv - self.nv;
        (to.nv, to.nf, to.stride) = (self.nv, self.nf, stride);
        to.basis.clear();
        to.basis.reserve(stride * nv);
        for v in 0..self.nv {
            to.basis.extend_from_slice(self.row(v));
            to.basis.resize((v + 1) * stride, 0);
        }
        to.x.clear();
        to.x.reserve(nv);
        to.x.extend_from_slice(&self.x);
        to.nz.clear();
        to.nz.extend_from_slice(&self.nz[..self.nf]);
    }

    /// New variables are unconstrained: a random value and a direction of their own.
    pub fn grow(&mut self, nv: usize, rng: &mut u64) {
        let new = nv - self.nv;
        if self.nf + new > self.stride {
            let mut wider = System::default();
            self.copy_to(nv, &mut wider);
            *self = wider;
        }
        self.basis.resize(nv * self.stride, 0);
        self.nz.truncate(self.nf);
        for v in 0..self.nv {
            self.basis[v * self.stride..][self.nf..self.nf + new].fill(0);
        }
        for v in self.nv..nv {
            self.basis[v * self.stride..][..self.stride].fill(0);
            self.basis[v * self.stride + self.nf] = 1;
            self.nz.push(1);
            self.nf += 1;
            self.x.push(fp::random(rng));
        }
        self.nv = nv;
    }

    #[inline]
    pub fn eval(&self, r: &[Term]) -> Fe {
        r.iter().fold(0, |s, t| fp::add(s, fp::scale(self.x[t.v as usize], t.c)))
    }

    /// Intersects the space with the hyperplane whose gradient along each direction is `g` and on
    /// which x is off by `value`.
    fn cut(&mut self, g: &[Fe], value: Fe) {
        let idx = &mut self.changed;
        idx.clear();
        idx.extend((0..self.nf as u32).filter(|&k| g[k as usize] != 0));
        let Some(piv) = idx.iter().copied().min_by_key(|&k| self.nz[k as usize]) else {
            return; // a contradiction: cannot happen for a relation that is true
        };
        let (piv, last) = (piv as usize, self.nf - 1);
        let inv = fp::inv(g[piv]);
        let nz = &mut self.nz[..self.nf];
        for (x, row) in self.x.iter_mut().zip(self.basis.chunks_exact_mut(self.stride)) {
            let row = &mut row[..g.len()];
            if row[piv] != 0 {
                let f = fp::mul(row[piv], inv);
                for &k in idx.iter() {
                    let k = k as usize;
                    let old = row[k];
                    let now = fp::sub(old, fp::mul(f, g[k]));
                    row[k] = now;
                    nz[k] = nz[k] + (now != 0) as u32 - (old != 0) as u32;
                }
                *x = fp::sub(*x, fp::mul(f, value));
            }
            row[piv] = row[last]; // the column of the pivot is now zero
        }
        nz[piv] = nz[last];
        self.nf = last;
    }

    /// Adds an equation that is off by `value`, which is not zero.
    pub fn add(&mut self, r: &[Term], value: Fe) {
        let mut g = std::mem::take(&mut self.gradient);
        g.clear();
        g.resize(self.nf, 0);
        for t in r {
            for (g, &b) in g.iter_mut().zip(self.row(t.v as usize)) {
                if b != 0 {
                    *g = fp::add(*g, fp::scale(b, t.c));
                }
            }
        }
        self.cut(&g, value);
        self.gradient = g;
    }

    /// Variables whose values determine a solution, one per direction of the basis.
    pub fn frame(&self) -> Vec<u16> {
        let mut frame = Vec::with_capacity(self.nf);
        let mut e = Echelon::new(self.nf);
        for v in 0..self.nv {
            if frame.len() == self.nf {
                break;
            }
            e.start().copy_from_slice(self.row(v));
            if e.reduce() {
                frame.push(v as u16);
            }
        }
        frame
    }

    /// `big` knows everything `self` knows and has more variables. How many independent relations
    /// does it hold between the variables of `self` that do not follow from `self`?
    pub fn gain(&self, frame: &[u16], big: &System) -> usize {
        let mut e = Echelon::new(big.nf);
        let new = |v: &&u16| {
            e.start().copy_from_slice(big.row(**v as usize));
            !e.reduce()
        };
        frame.iter().filter(new).count()
    }

    /// The same, and adds these relations.
    pub fn learn(&mut self, frame: &[u16], big: &System) -> usize {
        let (n, width) = (self.nf, big.nf);
        let mut e = Echelon { width, stride: width + n, rows: vec![], lead: vec![] };
        let mut gain = 0;
        for (i, &v) in frame.iter().enumerate() {
            let row = e.start();
            row[..width].copy_from_slice(big.row(v as usize));
            row[width + i] = 1;
            if e.reduce() {
                continue;
            }
            gain += 1;
            // a combination w of the frame that is constant on every solution of `big`
            let mut g = vec![0; self.nf];
            let mut value = 0;
            for (&w, &v) in e.last()[width..].iter().zip(frame) {
                let v = v as usize;
                if w == 0 {
                    continue;
                }
                for (g, &b) in g.iter_mut().zip(self.row(v)) {
                    if b != 0 {
                        *g = fp::add(*g, fp::mul(w, b));
                    }
                }
                value = fp::add(value, fp::mul(w, fp::sub(self.x[v], big.x[v])));
            }
            self.cut(&g, value);
        }
        gain
    }
}

/// Rows in echelon form over the first `width` columns.
struct Echelon {
    width: usize,
    stride: usize,
    rows: Vec<Fe>,
    lead: Vec<u32>,
}

impl Echelon {
    fn new(width: usize) -> Echelon {
        Echelon { width, stride: width, rows: vec![], lead: vec![] }
    }

    /// Space for the next row, all zero.
    fn start(&mut self) -> &mut [Fe] {
        let at = self.lead.len() * self.stride;
        self.rows.truncate(at);
        self.rows.resize(at + self.stride, 0);
        &mut self.rows[at..]
    }

    fn last(&self) -> &[Fe] {
        &self.rows[self.lead.len() * self.stride..]
    }

    /// Reduces the new row by the others; keeps it if it is independent.
    fn reduce(&mut self) -> bool {
        let (rows, row) = self.rows.split_at_mut(self.lead.len() * self.stride);
        for (i, &l) in self.lead.iter().enumerate() {
            let c = row[l as usize];
            if c == 0 {
                continue;
            }
            for (a, &b) in row.iter_mut().zip(&rows[i * self.stride..]) {
                if b != 0 {
                    *a = fp::sub(*a, fp::mul(c, b));
                }
            }
        }
        let Some(k) = row[..self.width].iter().position(|&a| a != 0) else {
            return false;
        };
        let inv = fp::inv(row[k]);
        row.iter_mut().filter(|a| **a != 0).for_each(|a| *a = fp::mul(*a, inv));
        self.lead.push(k as u32);
        true
    }
}
