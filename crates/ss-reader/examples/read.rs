//! Prints what the reader sees in the pictures it is given, as JSON would hold it.
//! `cargo run --release -p ss-reader --example read -- picture.png …`
#![allow(clippy::print_stdout, reason = "that is all it does")]

fn main() -> Result<(), Box<dyn std::error::Error>> {
    for path in std::env::args().skip(1) {
        println!("{path}");
        for line in ss_reader::read(&std::fs::read(&path)?)? {
            println!(
                "{:.3} {:.3} {:.3} {:.3} {}",
                line.x, line.y, line.wide, line.tall, line.text
            );
        }
    }
    Ok(())
}
