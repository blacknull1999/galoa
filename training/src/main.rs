mod data;
mod model;
mod run;
use data::Label;
use model::{Goal, Reader, Shape};
use std::path::PathBuf;

const HELP: &str = "ranker get                download the published candidate pools
ranker train [options]    train one model and measure it
ranker compare [options]  train the four models one after another and print one table
ranker test FILE          measure a saved model again
options: --reader liquid|transformer  --goal direct|energy  --width 192  --epochs 12  --batch 128  --rate 0.001  --seed 1
         --label acceptable|valid  --data data  --out runs  --limit 0";

fn main() { if let Err(e) = start() { eprintln!("{e}"); std::process::exit(1) } }
fn start() -> Result<(), String> {
    let l: Vec<String> = std::env::args().skip(1).collect();
    let of = |k: &str, d: &str| l.iter().position(|a| a.strip_prefix("--") == Some(k)).and_then(|i| l.get(i + 1)).cloned().unwrap_or(d.into());
    let n = |k: &str, d: &str| of(k, d).parse::<f64>().map_err(|_| format!("--{k} needs a number"));
    let reader = match &*of("reader", "liquid") { "liquid" => Reader::Liquid, "transformer" => Reader::Transformer, x => return Err(format!("unknown reader {x}")) };
    let goal = match &*of("goal", "direct") { "direct" => Goal::Direct, "energy" => Goal::Energy, x => return Err(format!("unknown goal {x}")) };
    let label = match &*of("label", "acceptable") { "acceptable" => Label::Acceptable, "valid" => Label::Valid, x => return Err(format!("unknown label {x}")) };
    let width = n("width", "192")? as usize;
    if width == 0 || width % 4 != 0 { return Err("--width must be a multiple of 4".into()) }
    let data = PathBuf::from(of("data", "data"));
    let plan = run::Plan { epochs: n("epochs", "12")?.max(1.0) as usize, batch: n("batch", "128")?.max(1.0) as usize, rate: n("rate", "0.001")?, seed: n("seed", "1")? as u64, out: PathBuf::from(of("out", "runs")) };
    let sets = || run::Sets::load(&data, label, n("limit", "0")? as usize);
    match l.first().map(|s| &**s) {
        Some("get") => data::get(&data),
        Some("train") => run::train(&sets()?, Shape { reader, goal, width }, &plan).map(|_| ()),
        Some("compare") => {
            let sets = sets()?;
            let mut rows = vec![];
            for reader in [Reader::Liquid, Reader::Transformer] { for goal in [Goal::Direct, Goal::Energy] { rows.push((format!("{reader:?} · {goal:?}"), run::train(&sets, Shape { reader, goal, width }, &plan)?)) } }
            println!("\n{}", run::table(&sets, &rows));
            Ok(())
        }
        Some("test") => run::test(&sets()?, &PathBuf::from(l.get(1).ok_or("which file?")?)),
        _ => { println!("{HELP}"); Ok(()) }
    }
}
