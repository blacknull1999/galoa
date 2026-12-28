//! Xếp đồ thị thành tầng: thứ được dùng nằm dưới thứ dùng nó, và ít đường cắt nhau.
use super::geom::*;
use std::collections::HashMap;

/// `at`: khung của từng nút, `lines`: các cạnh theo số thứ tự nút, `rows`: mép trên của từng tầng.
#[derive(Default)] pub struct Plan { pub at: Vec<(usize, R)>, pub lines: Vec<(usize, usize)>, pub rows: Vec<f32>, pub w: f32, pub h: f32 }
pub const TALL: f32 = 26.0;
pub fn plan(set: &[usize], next: &dyn Fn(usize) -> Vec<usize>, wide: &mut dyn FnMut(usize) -> f32, gap: f32) -> Plan {
    let n = set.len();
    let at: HashMap<usize, usize> = set.iter().enumerate().map(|(k, &i)| (i, k)).collect();
    let down: Vec<Vec<usize>> = set.iter().map(|&i| next(i).iter().filter_map(|j| at.get(j).copied()).collect()).collect();
    // Tầng = đường dài nhất từ trên xuống; giới hạn số lượt để dữ liệu có vòng không treo.
    let mut level = vec![0usize; n];
    for _ in 0..n.min(200) { let mut same = true; for i in 0..n { for &j in &down[i] { if j != i && level[j] <= level[i] && level[i] + 1 < n { level[j] = level[i] + 1; same = false } } } if same { break } }
    // Kéo nút lên sát thứ dùng nó đầu tiên thì cạnh ngắn hơn; ở đây giữ đường dài nhất nên đã đúng.
    let most = level.iter().max().map_or(0, |m| m + 1);
    let mut rows: Vec<Vec<usize>> = vec![vec![]; most];
    for i in 0..n { rows[level[i]].push(i) }
    let mut up = vec![vec![]; n];
    for i in 0..n { for &j in &down[i] { up[j].push(i) } }
    let mut pos = vec![0.0f32; n];
    for r in &rows { for (k, &i) in r.iter().enumerate() { pos[i] = k as f32 - r.len() as f32 / 2.0 } }
    for sweep in 0..8 {
        let order: Vec<usize> = if sweep % 2 == 0 { (0..most).collect() } else { (0..most).rev().collect() };
        for l in order {
            let side = if sweep % 2 == 0 { &up } else { &down };
            let mut r: Vec<(f32, usize)> = rows[l].iter().map(|&i| (if side[i].is_empty() { pos[i] } else { side[i].iter().map(|&j| pos[j]).sum::<f32>() / side[i].len() as f32 }, i)).collect();
            r.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (k, &(_, i)) in r.iter().enumerate() { pos[i] = k as f32 - r.len() as f32 / 2.0 }
            rows[l] = r.into_iter().map(|x| x.1).collect();
        }
    }
    let ws: Vec<f32> = set.iter().map(|&i| wide(i)).collect();
    // Tầng quá nhiều nút thì chia thành nhiều hàng, để bản đồ không dẹt.
    let cap = (ws.iter().sum::<f32>() * (TALL + gap)).sqrt().max(ws.iter().fold(0.0, |a: f32, b| a.max(*b))) * 1.6;
    let (mut o, mut y) = (Plan::default(), 0.0);
    let mut put: Vec<(usize, R)> = vec![];
    for r in &rows {
        o.rows.push(y);
        let mut lines: Vec<Vec<usize>> = vec![vec![]];
        let mut x = 0.0;
        for &i in r { if x + ws[i] > cap && x > 0.0 { lines.push(vec![]); x = 0.0 } x += ws[i] + 14.0; lines.last_mut().unwrap().push(i) }
        for l in lines { let long = l.iter().map(|&i| ws[i] + 14.0).sum::<f32>() - 14.0; let mut x = -long / 2.0; for i in l { put.push((i, rc(x, y, ws[i], TALL))); x += ws[i] + 14.0 } y += TALL + 12.0 }
        y += gap - 12.0;
    }
    let (l, r) = put.iter().fold((0.0f32, 0.0f32), |m, p| (m.0.min(p.1.x), m.1.max(p.1.r)));
    o.at = put.into_iter().map(|(i, r)| (set[i], rc(r.x - l, r.y, r.w(), r.h()))).collect();
    o.lines = (0..n).flat_map(|i| down[i].iter().map(move |&j| (i, j))).filter(|e| e.0 != e.1).map(|(i, j)| (set[i], set[j])).collect();
    (o.w, o.h) = (r - l, (y - gap).max(0.0));
    o
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn layers_go_down() {
        let next = |i: usize| match i { 0 => vec![1, 2], 1 => vec![3], 2 => vec![3], _ => vec![] };
        let p = plan(&[0, 1, 2, 3], &next, &mut |_| 60.0, 40.0);
        let y = |i: usize| p.at.iter().find(|a| a.0 == i).unwrap().1.y;
        assert!(y(0) < y(1) && y(1) == y(2) && y(2) < y(3) && p.lines.len() == 4 && p.w >= 134.0);
        for (a, b) in p.at.iter().flat_map(|a| p.at.iter().map(move |b| (a, b))).filter(|(a, b)| a.0 != b.0) { assert!(a.1.r <= b.1.x || b.1.r <= a.1.x || a.1.b <= b.1.y || b.1.b <= a.1.y) }
        assert!(plan(&[], &next, &mut |_| 9.0, 9.0).at.is_empty());
        plan(&[0, 1], &|i| vec![1 - i], &mut |_| 9.0, 9.0); // có vòng vẫn dừng
        assert!(plan(&(0..300).collect::<Vec<_>>(), &|_| vec![], &mut |_| 80.0, 30.0).w < 3000.0);
    }
}
