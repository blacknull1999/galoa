//! Đồ thị phụ thuộc của một tệp Lean: đọc bản xuất, bỏ mã chết, khử lặp, phân tầng, gom cụm.
//! Khử lặp ở mức nhân Lean: hai khai báo là một khi cây biểu thức của chúng, sau khi thay những bản trùng đã biết, là cùng một nút.
use super::json::{parse, V};
use std::collections::{HashMap, HashSet};

#[derive(Clone, PartialEq, Eq, Hash, Debug)] pub enum Exp { Bound(u32), Sort(String), Const(String, String), App(u32, u32), Lam(u32, u32), All(u32, u32), Let(u32, u32, u32), Num(String), Str(String), Proj(String, u32, u32), Odd }
#[derive(Clone, Debug, Default)] pub struct Decl { pub name: String, pub kind: String, pub sig: String, pub doc: String, pub aux: bool, pub from: usize, pub to: usize, pub levels: usize, pub ty: u32, pub val: Option<u32>, pub types: Vec<String>, pub values: Vec<String>, pub axioms: Vec<String> }
#[derive(Clone, Debug, Default, PartialEq)] pub struct Ext { pub name: String, pub kind: String, pub module: String, pub sig: String, pub doc: String }
/// Bản xuất thô của một tệp đã biên dịch.
#[derive(Clone, Debug, Default)] pub struct Raw { pub exps: Vec<Exp>, pub decls: Vec<Decl>, pub ext: Vec<Ext> }

/// Đã chứng minh; còn chờ thứ khác; chính nó còn bỏ trống.
#[derive(Clone, Copy, PartialEq, Debug, Default)] pub enum State { #[default] Proven, Waiting, Open }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub name: String, pub kind: String, pub sig: String, pub doc: String, pub code: String, pub from: usize, pub to: usize, pub state: State,
    /// Phụ thuộc trong phát biểu (với định nghĩa thì cả thân), và mọi phụ thuộc.
    pub says: Vec<usize>, pub uses: Vec<usize>,
    /// Thứ của Mathlib và Lean mà phát biểu nhắc tới.
    pub far: Vec<usize>,
    pub used: bool, pub depth: usize, pub cluster: usize, /** Bị trùng với khai báo này. */ pub same: Option<usize>, /** Nút mà mọi đường từ đích tới đây đều đi qua. */ pub gate: Option<usize>,
}
#[derive(Clone, Debug, Default, PartialEq)] pub struct Graph { pub nodes: Vec<Node>, pub ext: Vec<Ext>, pub goal: Option<usize>, pub axioms: Vec<String>, pub clusters: Vec<(usize, usize)> }
pub const SOUND: [&str; 3] = ["propext", "Classical.choice", "Quot.sound"];

/// Tên để người đọc: bỏ phần đầu của khai báo riêng tư.
pub fn short(n: &str) -> &str { n.strip_prefix("_private.").and_then(|r| r.split_once(".0.")).map_or(n, |r| r.1) }

impl Raw {
    pub fn read(s: &str) -> Option<Raw> {
        let mut r = Raw::default();
        for l in s.lines() {
            let Some((tag, rest)) = l.split_once('\t') else { continue };
            match tag {
                "E" => {
                    let f: Vec<&str> = rest.split('\t').collect();
                    let n = |i: usize| f.get(i).and_then(|x| x.parse::<u32>().ok());
                    // Nút con luôn đứng trước nút cha.
                    let k = |i: usize| n(i).filter(|x| (*x as usize) < r.exps.len());
                    r.exps.push(match *f.first()? { "B" => Exp::Bound(n(1)?), "S" => Exp::Sort(f.get(1)?.to_string()), "C" => Exp::Const(f.get(1)?.to_string(), f.get(2).unwrap_or(&"").to_string()), "A" => Exp::App(k(1)?, k(2)?), "L" => Exp::Lam(k(1)?, k(2)?), "F" => Exp::All(k(1)?, k(2)?), "T" => Exp::Let(k(1)?, k(2)?, k(3)?), "N" => Exp::Num(f.get(1)?.to_string()), "R" => Exp::Str(f[1..].join("\t")), "P" => Exp::Proj(f.get(1)?.to_string(), n(2)?, k(3)?), _ => Exp::Odd });
                }
                "D" => {
                    let v = parse(rest)?;
                    let list = |k: &str| v.get(k).list().iter().map(|x| x.str().to_string()).collect();
                    let id = |k: &str| v.n(k).map(|n| n as u32).filter(|n| (*n as usize) < r.exps.len());
                    r.decls.push(Decl { name: v.s("name").into(), kind: v.s("kind").into(), sig: v.s("sig").into(), doc: v.s("doc").trim().into(), aux: v.b("aux"), from: v.i("from").max(0) as usize, to: v.i("to").max(0) as usize, levels: v.i("levels").max(0) as usize, ty: id("type")?, val: id("value"), types: list("types"), values: list("values"), axioms: list("axioms") });
                }
                "X" => { let v = parse(rest)?; r.ext.push(Ext { name: v.s("name").into(), kind: v.s("kind").into(), module: v.s("mod").into(), sig: v.s("sig").into(), doc: v.s("doc").trim().into() }) }
                _ => {}
            }
        }
        (!r.decls.is_empty()).then_some(r)
    }
    pub fn find(&self, name: &str) -> Option<&Decl> { self.decls.iter().find(|d| d.name == name) }
    /// Mỗi khai báo thuộc về khai báo nào do người viết: `P.mk`, `P.rec` về `P`, `goal._proof_1` về `goal`. None: không của ai, sẽ được nối xuyên qua.
    fn owners(&self) -> Vec<Option<usize>> {
        let kinds = ["structure", "class", "inductive"];
        let by: HashMap<&str, usize> = self.decls.iter().enumerate().map(|(i, d)| (&*d.name, i)).collect();
        let up = |i: usize| { let mut l = vec![]; let mut n = &*self.decls[i].name; while let Some((p, _)) = n.rsplit_once('.') { if let Some(j) = by.get(p) { l.push(*j) } n = p } l };
        let mine: Vec<bool> = (0..self.decls.len()).map(|i| { let d = &self.decls[i]; !d.aux && !up(i).iter().any(|&j| { let p = &self.decls[j]; kinds.contains(&&*p.kind) && p.from <= d.from && d.to <= p.to }) }).collect();
        (0..self.decls.len()).map(|i| if mine[i] { Some(i) } else { up(i).into_iter().find(|&j| mine[j]) }).collect()
    }
}
/// Kho nút dùng chung cho nhiều bản xuất: hai cây giống nhau thì cùng một số.
#[derive(Default)] struct Pool { ids: HashMap<Exp, u32> }
impl Pool {
    fn put(&mut self, e: Exp) -> u32 { let n = self.ids.len() as u32; *self.ids.entry(e).or_insert(n) }
    /// Nạp cả bản xuất, đổi tên hằng theo `to`. Trả về số mới của từng nút.
    fn load(&mut self, r: &Raw, to: &HashMap<&str, &str>) -> Vec<u32> {
        let mut m: Vec<u32> = Vec::with_capacity(r.exps.len());
        for e in &r.exps {
            let g = |i: &u32| m[*i as usize];
            let e = match e { Exp::App(a, b) => Exp::App(g(a), g(b)), Exp::Lam(a, b) => Exp::Lam(g(a), g(b)), Exp::All(a, b) => Exp::All(g(a), g(b)), Exp::Let(a, b, c) => Exp::Let(g(a), g(b), g(c)), Exp::Proj(n, i, b) => Exp::Proj(n.clone(), *i, g(b)), Exp::Const(n, l) => Exp::Const(to.get(&**n).map_or_else(|| n.clone(), |s| s.to_string()), l.clone()), e => e.clone() };
            m.push(self.put(e));
        }
        m
    }
}
/// `b` có đúng là chứng minh phát biểu `goal` của `a` không: cùng kiểu, và mọi định nghĩa mà phát biểu dựa vào còn nguyên.
pub fn same_claim(a: &Raw, b: &Raw, goal: &str) -> Result<(), String> {
    let mut p = Pool::default();
    let none = HashMap::new();
    let (ma, mb) = (p.load(a, &none), p.load(b, &none));
    let (mut todo, mut seen) = (vec![goal.to_string()], HashSet::new());
    while let Some(n) = todo.pop() {
        if !seen.insert(n.clone()) { continue }
        let Some(x) = a.find(&n) else { if b.find(&n).is_some() { return Err(format!("`{n}` was redefined")) } continue };
        let y = b.find(&n).ok_or_else(|| format!("`{n}` is missing"))?;
        if x.levels != y.levels || ma[x.ty as usize] != mb[y.ty as usize] { return Err(format!("the statement of `{n}` was changed; it must stay exactly: {}", x.sig)) }
        todo.extend(x.types.iter().cloned());
        if x.kind == "theorem" { continue }
        if x.kind != y.kind || x.val.map(|v| ma[v as usize]) != y.val.map(|v| mb[v as usize]) { return Err(format!("the definition of `{n}` was changed")) }
        todo.extend(x.values.iter().cloned());
    }
    Ok(())
}

impl Graph {
    pub fn new(r: &Raw, src: &str, goal: &str) -> Graph {
        let own = r.owners();
        let heads: Vec<usize> = { let mut v: Vec<usize> = (0..own.len()).filter(|&i| own[i] == Some(i)).collect(); v.sort_by_key(|&i| (r.decls[i].from, r.decls[i].name.clone())); v };
        let at: HashMap<usize, usize> = heads.iter().enumerate().map(|(n, &i)| (i, n)).collect();
        let by: HashMap<&str, usize> = r.decls.iter().enumerate().map(|(i, d)| (&*d.name, i)).collect();
        let far: HashMap<&str, usize> = r.ext.iter().enumerate().map(|(i, e)| (&*e.name, i)).collect();
        let lines: Vec<&str> = src.lines().collect();
        // Đi từ một nhóm hằng tới các nút, xuyên qua những khai báo phụ không của ai.
        let reach = |me: usize, start: &[&String]| {
            let (mut o, mut x, mut todo, mut seen) = (vec![], vec![], start.iter().map(|s| s.as_str()).collect::<Vec<_>>(), HashSet::new());
            while let Some(n) = todo.pop() {
                if !seen.insert(n) { continue }
                if let Some(&i) = by.get(n) { match own[i] { Some(j) => if j != me { o.push(at[&j]) }, None => todo.extend(r.decls[i].types.iter().chain(&r.decls[i].values).map(|s| s.as_str())) } }
                else if let Some(&e) = far.get(n) { x.push(e) }
            }
            o.sort(); o.dedup(); x.sort(); x.dedup();
            (o, x)
        };
        let mut g = Graph { ext: r.ext.clone(), ..Default::default() };
        for &i in &heads {
            let d = &r.decls[i];
            let group: Vec<&Decl> = (0..own.len()).filter(|&j| own[j] == Some(i)).map(|j| &r.decls[j]).collect();
            let proof = d.kind == "theorem";
            let all: Vec<&String> = group.iter().flat_map(|d| d.types.iter().chain(&d.values)).collect();
            let said: Vec<&String> = if proof { d.types.iter().collect() } else { group.iter().filter(|q| q.name == d.name || !q.aux).flat_map(|d| d.types.iter().chain(&d.values)).collect() };
            let ((says, far), (uses, _)) = (reach(i, &said), reach(i, &all));
            let state = if group.iter().any(|q| q.values.iter().chain(&q.types).any(|v| v == "sorryAx")) { State::Open } else if d.axioms.iter().any(|a| a == "sorryAx") { State::Waiting } else { State::Proven };
            let code = lines.get(d.from.max(1) - 1..d.to.min(lines.len())).unwrap_or(&[]).join("\n");
            g.nodes.push(Node { name: d.name.clone(), kind: d.kind.clone(), sig: d.sig.clone(), doc: d.doc.clone(), code, from: d.from, to: d.to, state, says, uses, far, ..Default::default() });
        }
        g.goal = g.nodes.iter().position(|n| n.name == goal).or_else(|| g.nodes.iter().rposition(|n| n.kind == "theorem"));
        if let Some(d) = g.goal.map(|i| &r.decls[heads[i]]) { g.axioms = d.axioms.clone() }
        g.twins(r, &heads);
        g.shape();
        g
    }
    /// Khử lặp: định lý trùng khi cùng phát biểu, định nghĩa trùng khi cùng kiểu và cùng thân. Làm lại tới ba lượt vì gộp hai cái có thể làm lộ thêm bản trùng.
    fn twins(&mut self, r: &Raw, heads: &[usize]) {
        for _ in 0..3 {
            let to: HashMap<&str, &str> = (0..heads.len()).filter_map(|i| Some((&*r.decls[heads[i]].name, &*r.decls[heads[self.root(self.nodes[i].same?)]].name))).collect();
            let m = Pool::default().load(r, &to);
            let mut first: HashMap<(usize, u32, Option<u32>), usize> = HashMap::new();
            let mut new = 0;
            for i in 0..heads.len() {
                let d = &r.decls[heads[i]];
                if self.nodes[i].same.is_some() || Some(i) == self.goal || !matches!(&*d.kind, "theorem" | "def") { continue }
                let key = (d.levels, m[d.ty as usize], if d.kind == "theorem" { None } else { d.val.map(|v| m[v as usize]) });
                match first.get(&key) {
                    // Không gộp vào bản còn bỏ trống khi bản này đã xong.
                    Some(&j) if self.nodes[j].kind == self.nodes[i].kind && (self.nodes[j].state == State::Proven || self.nodes[i].state != State::Proven) => { self.nodes[i].same = Some(j); new += 1 }
                    Some(_) => {}
                    None => { first.insert(key, i); }
                }
            }
            if new == 0 { break }
        }
    }
    pub fn root(&self, mut i: usize) -> usize { while let Some(j) = self.nodes[i].same { i = j } i }
    /// Phụ thuộc sau khi đã gộp bản trùng.
    pub fn next(&self, i: usize) -> Vec<usize> { let mut v: Vec<usize> = self.nodes[i].uses.iter().map(|&j| self.root(j)).filter(|&j| j != i).collect(); v.sort(); v.dedup(); v }
    pub fn users(&self, i: usize) -> Vec<usize> { (0..self.nodes.len()).filter(|&j| self.nodes[j].same.is_none() && self.next(j).contains(&i)).collect() }
    /// Mọi thứ tới được từ `from` theo `f`, kể cả nó.
    pub fn reach(&self, from: &[usize], f: impl Fn(usize) -> Vec<usize>) -> Vec<usize> {
        let (mut seen, mut todo) = (vec![false; self.nodes.len()], from.to_vec());
        while let Some(i) = todo.pop() { if !std::mem::replace(&mut seen[i], true) { todo.extend(f(i)) } }
        (0..seen.len()).filter(|&i| seen[i]).collect()
    }
    /// Chuỗi định nghĩa mà phát biểu của `i` dựa vào. Đây là thứ con người cần đọc; chứng minh đã có nhân Lean lo.
    pub fn chain(&self, i: usize) -> Vec<usize> { self.reach(&[i], |j| self.nodes[j].says.iter().map(|&k| self.root(k)).collect()) }
    /// Mã chết, độ sâu, nút chặn và cụm.
    fn shape(&mut self) {
        let n = self.nodes.len();
        let Some(goal) = self.goal else { return };
        for i in self.reach(&[goal], |i| self.next(i)) { self.nodes[i].used = true }
        let next: Vec<Vec<usize>> = (0..n).map(|i| self.next(i)).collect();
        // Thứ tự: phụ thuộc đứng trước. Đồ thị của nhân Lean không có vòng; dữ liệu hỏng có vòng thì cạnh ngược bị bỏ qua.
        let (mut order, mut mark) = (vec![], vec![0u8; n]);
        for s in 0..n { let mut st = vec![(s, 0)]; while let Some((i, k)) = st.pop() { if k == 0 { if mark[i] != 0 { continue } mark[i] = 1 } if let Some(&j) = next[i].get(k) { st.push((i, k + 1)); if mark[j] == 0 { st.push((j, 0)) } } else { mark[i] = 2; order.push(i) } } }
        let mut rank = vec![0; n];
        for (k, &i) in order.iter().enumerate() { rank[i] = k; self.nodes[i].depth = next[i].iter().filter(|&&j| rank[j] < k).map(|&j| self.nodes[j].depth + 1).max().unwrap_or(0) }
        // Nút chặn (dominator): đi từ đích xuống, giao các đường của mọi cha.
        let mut gate: Vec<Option<usize>> = vec![None; n];
        gate[goal] = Some(goal);
        for &j in order.iter().rev().filter(|&&j| j != goal && self.nodes[j].used) {
            let mut g: Option<usize> = None;
            for i in (0..n).filter(|&i| self.nodes[i].used && gate[i].is_some() && next[i].contains(&j)) {
                g = Some(match g { None => i, Some(mut a) => { let mut b = i; while a != b { if rank[a] < rank[b] { a = gate[a].unwrap_or(goal) } else { b = gate[b].unwrap_or(goal) } } a } });
            }
            gate[j] = g;
        }
        // Cụm: phần cây chặn dưới mỗi con của đích. Cụm một nút thì về cụm chung của đích.
        let mut top = vec![goal; n];
        for i in 0..n { let mut a = i; while let Some(g) = gate[a].filter(|&g| g != a) { if g == goal { break } a = g } top[i] = if self.nodes[i].used { a } else { goal } }
        let count = |t: usize| (0..n).filter(|&i| self.nodes[i].used && top[i] == t).count();
        let mut heads: Vec<(usize, usize)> = (0..n).filter(|&i| i != goal && self.nodes[i].used && top[i] == i).map(|i| (i, count(i))).filter(|c| c.1 > 1).collect();
        heads.sort_by_key(|c| std::cmp::Reverse(c.1));
        let ids: Vec<usize> = (0..n).map(|i| heads.iter().position(|h| h.0 == top[i]).map_or(0, |k| k + 1)).collect();
        self.clusters = vec![(goal, (0..n).filter(|&i| self.nodes[i].used && ids[i] == 0).count())];
        self.clusters.extend(heads);
        for i in 0..n { self.nodes[i].cluster = ids[i]; self.nodes[i].gate = gate[i].filter(|&g| g != i) }
    }
    pub fn live(&self) -> impl Iterator<Item = usize> + '_ { (0..self.nodes.len()).filter(|&i| self.nodes[i].used && self.nodes[i].same.is_none()) }
    pub fn find(&self, name: &str) -> Option<usize> { self.nodes.iter().position(|n| n.name == name).or_else(|| self.nodes.iter().position(|n| short(&n.name) == name)) }
    pub fn open(&self) -> Vec<usize> { (0..self.nodes.len()).filter(|&i| self.nodes[i].state == State::Open).collect() }
    /// Không còn chỗ trống và không dùng tiên đề lạ.
    pub fn solved(&self) -> bool { self.goal.is_some_and(|g| self.nodes[g].state == State::Proven) && self.axioms.iter().all(|a| SOUND.contains(&&**a)) }
    /// Đường ngắn nhất từ đích xuống `i`.
    pub fn path(&self, i: usize) -> Vec<usize> {
        let Some(g) = self.goal else { return vec![] };
        let (mut from, mut q) = (HashMap::from([(g, g)]), std::collections::VecDeque::from([g]));
        while let Some(a) = q.pop_front() { if a == i { let mut p = vec![i]; while p[p.len() - 1] != g { p.push(from[&p[p.len() - 1]]) } p.reverse(); return p } for b in self.next(a) { from.entry(b).or_insert_with(|| { q.push_back(b); a }); } }
        vec![]
    }
    pub fn dump(&self) -> V {
        let ids = |v: &[usize]| V::Arr(v.iter().map(|i| V::from(*i)).collect());
        crate::obj! { "goal" => self.goal, "axioms" => self.axioms.iter().map(V::from).collect::<Vec<_>>(),
            "ext" => self.ext.iter().map(|e| crate::arr![&e.name, &e.kind, &e.module, &e.sig, &e.doc]).collect::<Vec<_>>(),
            "nodes" => self.nodes.iter().map(|n| crate::obj! { "name" => &n.name, "kind" => &n.kind, "sig" => &n.sig, "doc" => &n.doc, "code" => &n.code, "from" => n.from, "to" => n.to, "state" => n.state as usize, "says" => ids(&n.says), "uses" => ids(&n.uses), "far" => ids(&n.far), "same" => n.same }).collect::<Vec<_>>() }
    }
    pub fn load(v: &V) -> Graph {
        let n = v.get("nodes").list().len();
        let ids = |v: &V, most: usize| -> Vec<usize> { v.list().iter().filter_map(|x| x.num()).map(|x| x as usize).filter(|x| *x < most).collect() };
        let text = |v: &V| v.list().iter().map(|a| a.str().to_string()).collect::<Vec<_>>();
        let ext: Vec<Ext> = v.get("ext").list().iter().map(|e| { let t = text(e); let g = |i: usize| t.get(i).cloned().unwrap_or_default(); Ext { name: g(0), kind: g(1), module: g(2), sig: g(3), doc: g(4) } }).collect();
        let nodes = v.get("nodes").list().iter().enumerate().map(|(i, x)| Node { name: x.s("name").into(), kind: x.s("kind").into(), sig: x.s("sig").into(), doc: x.s("doc").into(), code: x.s("code").into(), from: x.i("from").max(0) as usize, to: x.i("to").max(0) as usize, state: match x.i("state") { 0 => State::Proven, 1 => State::Waiting, _ => State::Open }, says: ids(x.get("says"), n), uses: ids(x.get("uses"), n), far: ids(x.get("far"), ext.len()), same: x.n("same").map(|s| s as usize).filter(|s| *s < i), ..Default::default() }).collect();
        let mut g = Graph { nodes, ext, goal: v.n("goal").map(|g| g as usize).filter(|g| *g < n), axioms: text(v.get("axioms")), clusters: vec![] };
        g.shape();
        g
    }
}

#[cfg(test)]
pub mod tests { use super::*;
    pub const SRC: &str = include_str!("../../tests/mau/Sol.lean");
    pub const OUT: &str = include_str!("../../tests/mau/Sol.txt");
    pub fn sample() -> Graph { Graph::new(&Raw::read(OUT).unwrap(), SRC, "goal") }
    #[test] fn finds_dead_and_twins() {
        let g = sample();
        let n = |s: &str| &g.nodes[g.find(s).unwrap()];
        let names: Vec<&str> = g.nodes.iter().map(|n| &*n.name).collect();
        assert_eq!(names, ["Even'", "a1", "a2", "dead", "P", "hole", "goal"]); // P.mk, P.rec, goal._proof_1_1… đã gập lại
        assert_eq!(n("a2").same, g.find("a1"));
        assert!(!n("dead").used && !n("P").used && n("a1").used && n("Even'").used);
        assert_eq!((n("hole").state, n("goal").state), (State::Open, State::Proven));
        assert_eq!(g.next(g.goal.unwrap()), [g.find("Even'").unwrap(), g.find("a1").unwrap()]);
        assert_eq!((n("Even'").depth, n("a1").depth, n("goal").depth), (0, 1, 2));
        assert_eq!(g.chain(g.goal.unwrap()), [g.find("Even'").unwrap(), g.goal.unwrap()]);
        assert!(g.solved() && n("Even'").code.contains("∃ k") && n("Even'").far.iter().any(|&e| g.ext[e].name == "Exists"));
        assert_eq!(g.path(0).len(), 2);
    }
    #[test] fn keeps_after_saving() { let g = sample(); assert_eq!(Graph::load(&parse(&g.dump().dump()).unwrap()), g) }
    #[test] fn spots_a_changed_claim() {
        let a = Raw::read(OUT).unwrap();
        assert!(same_claim(&a, &a, "goal").is_ok());
        let mut b = a.clone();
        b.decls.retain(|d| d.name != "Even'");
        assert!(same_claim(&a, &b, "goal").is_err());
        let (mut b, hole) = (a.clone(), a.find("hole").unwrap().ty);
        b.decls.iter_mut().find(|d| d.name == "goal").unwrap().ty = hole;
        assert!(same_claim(&a, &b, "goal").is_err());
        let mut b = a.clone();
        b.decls.iter_mut().find(|d| d.name == "Even'").unwrap().val = Some(0); // đổi định nghĩa mà giữ phát biểu
        assert!(same_claim(&a, &b, "goal").is_err());
    }
    /// Dữ liệu hỏng, có vòng: không sập, không lặp mãi.
    #[test] fn survives_garbage() {
        let b = OUT.as_bytes();
        let mut n = 5u32;
        for _ in 0..60 { let mut c = b.to_vec(); for _ in 0..20 { n ^= n << 13; n ^= n >> 17; n ^= n << 5; let i = n as usize % c.len(); c[i] = b'0' + (n >> 16) as u8 % 10 } if let Some(r) = Raw::read(&String::from_utf8_lossy(&c)) { let g = Graph::new(&r, SRC, "goal"); let _ = Graph::load(&g.dump()); } }
        let g = Graph::load(&parse(r#"{"goal":0,"nodes":[{"name":"a","uses":[1],"says":[1]},{"name":"b","uses":[0,9,-1],"same":7}]}"#).unwrap());
        assert_eq!(g.nodes.len(), 2);
        g.chain(0); g.path(1);
    }
}
