mod agent;
mod ui;

use std::io::IsTerminal;

fn main() {
    if let Err(error) = run() {
        eprintln!("BlackHill Authenticator Agent failed: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let runtime = tokio::runtime::Runtime::new()?;
    if std::env::var("BLACKHILL_POLKIT_BACKEND").as_deref() == Ok("native") {
        if std::env::var("BLACKHILL_UI").as_deref() != Ok("python-gtk4") {
            return Err(
                "The experimental native Polkit backend requires BLACKHILL_UI=python-gtk4".into(),
            );
        }
        return agent::run_native(&runtime);
    }
    if std::env::var("BLACKHILL_UI").as_deref() == Ok("python-gtk4") {
        return runtime.block_on(agent::run(Some(ui::UiSender::Python)));
    }
    if let Err(error) = gtk4::init() {
        eprintln!("GTK initialization failed: {error}");
        if !std::io::stdin().is_terminal() {
            return Err("GTK unavailable and no terminal is attached".into());
        }
        eprintln!("Using terminal authentication.");
        return runtime.block_on(agent::run(None));
    }

    let (sender, receiver) = ui::channel();
    let shutdown = sender.clone();
    let worker = std::thread::spawn(move || {
        let result = runtime.block_on(agent::run(Some(sender)));
        shutdown.shutdown();
        result
    });
    receiver.run();
    worker.join().map_err(|_| "Polkit agent thread panicked")?
}
