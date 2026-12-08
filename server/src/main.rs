mod api;

use std::sync::Arc;

use clap::Parser;
use makhos_engine::Tablebase;
use tracing_subscriber::EnvFilter;

#[derive(Parser, Debug)]
#[command(
    name = "makhos-server",
    version,
    about = "Local best-move calculator for Makhos Thai"
)]
struct Args {
    /// Address to bind. Use 0.0.0.0 to allow devices on your LAN.
    #[arg(long, default_value = "127.0.0.1")]
    host: String,

    /// Port to listen on.
    #[arg(long, default_value_t = 8787)]
    port: u16,

    /// Directory containing generated 3–4 piece DTM tablebases.
    #[arg(long, default_value = "data/tablebases")]
    tablebase_dir: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args = Args::parse();
    let address = format!("{}:{}", args.host, args.port);
    let listener = tokio::net::TcpListener::bind(&address).await?;
    let local = listener.local_addr()?;

    let tablebase_exists = std::path::Path::new(&args.tablebase_dir).exists();
    let tablebase = Arc::new(Tablebase::open(args.tablebase_dir.clone()));

    println!("Makhos Thai calculator: http://{local}");
    println!(
        "Tablebases: {} ({})",
        args.tablebase_dir,
        if tablebase_exists {
            "loaded lazily"
        } else {
            "not generated yet"
        }
    );
    println!("Press Ctrl+C to stop.");

    axum::serve(listener, api::router(tablebase))
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}
