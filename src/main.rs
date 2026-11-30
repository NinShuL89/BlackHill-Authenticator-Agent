mod agent;
mod ui;

fn main() {
    if let Err(error) = run() {
        eprintln!("BlackHill Authenticator Agent failed: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let runtime = tokio::runtime::Runtime::new()?;
    agent::run(&runtime)
}
