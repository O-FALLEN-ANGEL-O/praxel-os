//! praxel-icons add <file> <folder> [name]   : reads a pack into a folder of its own
//! praxel-icons own <file> <folder> [name]   : adds it to the icons that are already there
//! praxel-icons dress <folder> <style>       : what it has for the list on the input ({"want": [...], "pick": [...]})
//! praxel-icons find <folder> <text> [style] [from] [most]
//! praxel-icons get <folder> <number>        : one picture
use praxel_icons::{names::Want, Set};
use std::{
    io::{Read, Write},
    path::Path,
};

#[derive(serde::Deserialize)]
struct Ask {
    want: Vec<Want>,
    #[serde(default)]
    pick: Vec<u32>,
}
fn run(a: &[String]) -> Option<Result<Vec<u8>, String>> {
    let at = |i: usize| a.get(i).map(String::as_str);
    let dir = |i| Set::open(Path::new(at(i)?));
    let text = |v: serde_json::Value| Some(Ok(v.to_string().into_bytes()));
    match (at(0)?, at(1)?) {
        (how @ ("add" | "own"), file) => {
            let r = Set::make(Path::new(file), at(3).unwrap_or(file), Path::new(at(2)?), how == "own", 1500 << 20);
            Some(r.map(|(about, from)| serde_json::json!({ "about": about, "from": from }).to_string().into_bytes()))
        }
        ("dress", _) => {
            let mut t = String::new();
            std::io::stdin().read_to_string(&mut t).ok()?;
            let ask: Ask = serde_json::from_str(&t).ok()?;
            text(dir(1)?.dress(at(2).unwrap_or(""), &ask.want, &ask.pick))
        }
        ("find", _) => text(dir(1)?.find(
            at(2)?,
            at(3).unwrap_or(""),
            at(4).and_then(|x| x.parse().ok()).unwrap_or(0),
            at(5).and_then(|x| x.parse().ok()).unwrap_or(60),
        )),
        ("get", _) => Some(Ok(dir(1)?.picture(at(2)?.parse().ok()?)?.1)),
        _ => None,
    }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match run(&a) {
        Some(Ok(b)) => drop(std::io::stdout().write_all(&b)),
        Some(Err(e)) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
        None => {
            eprintln!("praxel-icons add|own <file> <folder> [name], dress <folder> <style>, find <folder> <text>, get <folder> <number>");
            std::process::exit(2);
        }
    }
}
