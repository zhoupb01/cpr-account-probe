//! 在标准输入输出上运行宿主管理会话

use cpr_account_probe::{manifest, plugin};
use gateway_plugin_sdk::{
    CallBudgets, Stage,
    client::{PluginSession, SessionConfig, SessionError},
};
use std::time::{SystemTime, UNIX_EPOCH};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut session = PluginSession::accept(
        tokio::io::stdin(),
        tokio::io::stdout(),
        SessionConfig::default(),
    )
    .await?;
    let manifest = manifest()?;
    if session.handshake().plugin_id != manifest.plugin_id()?
        || session.handshake().contributes != manifest.contributes
    {
        return Err(SessionError::Handshake.into());
    }
    session.set_call_budgets(CallBudgets::from([(Stage::Management, 180_000)]))?;
    session.run(plugin(manifest, now_ms)?).await?;
    Ok(())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}
