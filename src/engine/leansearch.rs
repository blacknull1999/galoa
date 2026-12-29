use super::{json::{parse, V}, net};

const SITE: &str = "https://leansearch.net/search";

pub fn search(queries: &[&str], most: usize) -> Result<Vec<Vec<String>>, String> { ask(SITE, queries, most) }
fn ask(site: &str, queries: &[&str], most: usize) -> Result<Vec<Vec<String>>, String> {
    let body = crate::obj! { "query" => V::Arr(queries.iter().map(|q| V::Str(q.to_string())).collect()), "num_results" => most }.dump();
    let heads = [("Content-Type", "application/json".to_string()), ("Accept", "application/json".to_string())];
    let mut r = net::send("POST", site, &heads, body.as_bytes(), 20_000)?;
    if r.status != 200 { return Err(format!("HTTP {}", r.status)) }
    let found = read(&r.text(4_000_000)).ok_or("unreadable answer")?;
    if found.iter().all(Vec::is_empty) { Err("no results".into()) } else { Ok(found) }
}
fn read(answer: &str) -> Option<Vec<Vec<String>>> {
    let V::Arr(groups) = parse(answer)? else { return None };
    Some(groups.iter().map(|g| g.list().iter().filter_map(|x| line(x.get("result"))).collect()).collect())
}
fn line(x: &V) -> Option<String> {
    let name = x.get("name").list().iter().map(V::str).collect::<Vec<_>>().join(".");
    let flat = |k: &str| x.s(k).split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() { return None }
    Some(format!("{} {name} : {}", flat("kind"), flat("type")).trim().into())
}

#[cfg(test)]
mod tests { use super::*;
    use std::{io::{Read, Write}, net::TcpListener};
    const ANSWER: &str = r#"[[{"result":{"name":["Nat","exists_infinite_primes"],"kind":"theorem","type":"∀ (n : ℕ),\n  ∃ p, n ≤ p ∧ Nat.Prime p"},"distance":0.1},{"result":{"name":[]}}],[]]"#;
    fn serve(status: &'static str, answer: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}/search", l.local_addr().unwrap());
        (at, std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let (mut got, mut b) = (String::new(), [0; 4096]);
            while !got.ends_with('}') { let n = s.read(&mut b).unwrap(); if n == 0 { break } got += &String::from_utf8_lossy(&b[..n]); }
            write!(s, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len()).unwrap();
            got
        }))
    }
    #[test] fn asks_all_at_once() {
        let (at, t) = serve("200 OK", ANSWER);
        assert_eq!(ask(&at, &["infinitely many primes", "x"], 8).unwrap(), [vec!["theorem Nat.exists_infinite_primes : ∀ (n : ℕ), ∃ p, n ≤ p ∧ Nat.Prime p".to_string()], vec![]]);
        let got = t.join().unwrap();
        assert!(got.starts_with("POST /search") && got.contains(r#""query":["infinitely many primes","x"]"#) && got.contains(r#""num_results":8"#), "{got}");
    }
    #[test] fn reports_failures() {
        for (status, answer) in [("503 Busy", ANSWER), ("200 OK", "<html>"), ("200 OK", "[[]]"), ("200 OK", r#"{"detail":"x"}"#)] {
            let (at, t) = serve(status, answer);
            assert!(ask(&at, &["x"], 8).is_err(), "{status} {answer}");
            t.join().unwrap();
        }
    }
    #[test] #[ignore] fn real_leansearch() {
        let r = search(&["there are infinitely many prime numbers", "Cauchy-Schwarz inequality for the inner product"], 5).unwrap();
        println!("{r:#?}");
        assert!(r.len() == 2 && r[0].iter().any(|x| x.contains("infinite")) && r[1].iter().any(|x| x.contains("inner")));
    }
}
