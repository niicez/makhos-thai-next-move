use std::path::PathBuf;

use makhos_engine::tablebase;

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(
        args.next()
            .unwrap_or_else(|| "data/tablebases".to_string()),
    );
    let max_pieces = args
        .next()
        .and_then(|value| value.parse::<u8>().ok())
        .unwrap_or(4)
        .min(4);

    println!(
        "generating {max_pieces}-piece tablebases into {}",
        dir.display()
    );

    match tablebase::generate_up_to(&dir, max_pieces) {
        Ok(stats) => println!(
            "generated {} configs / {} positions into {}",
            stats.configs,
            stats.positions,
            dir.display()
        ),
        Err(error) => {
            eprintln!("tablebase generation failed: {error}");
            std::process::exit(1);
        }
    }
}
