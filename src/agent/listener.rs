use zbus_polkit_agent::polkit_agent_instance;

use super::session::{BlackHillAgent, authenticate, cancel_authentication};
use crate::ui::UiSender;

const OBJECT_PATH: &str = "/org/blackhill/PolicyKit1/AuthenticationAgent";

pub async fn run(ui: Option<UiSender>) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _connection = polkit_agent_instance(
        move || BlackHillAgent { ui },
        authenticate,
        cancel_authentication,
    )
    .connect(OBJECT_PATH)
    .await?;

    println!("BlackHill Auth registered successfully.");
    println!("Waiting for Polkit authentication requests...");
    println!("Press Ctrl+C to stop.");

    tokio::signal::ctrl_c().await?;

    println!();
    println!("Stopping BlackHill Auth...");

    Ok(())
}
