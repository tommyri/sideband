//! Reads an app file and says whether a server would take it.
#![allow(clippy::all, clippy::pedantic)]
use std::io::Read;
fn main() {
    let mut bytes = Vec::new();
    let read = std::io::stdin().read_to_end(&mut bytes);
    match read.map_err(|e| e.to_string()).and_then(|_| ss_apps::Package::open(&bytes)) {
        Ok(p) => println!("{}", p.asks().join("\n")),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
