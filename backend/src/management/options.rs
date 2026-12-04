//! 按宿主顺序收集可选的 Key 和账号

use gateway_plugin_sdk::{
    PluginFault,
    call::{data::AccountFactsQuery, host::KeyListRequest},
    client::HostClient,
};
use serde_json::{Value, json};

pub(super) async fn list(host: &HostClient) -> Result<Value, PluginFault> {
    let mut keys = Vec::new();
    let mut cursor = None;
    loop {
        let page = host
            .list_keys(KeyListRequest { cursor, limit: 200 })
            .await?;
        keys.extend(page.keys);
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    let mut accounts = Vec::new();
    let mut cursor = None;
    loop {
        let page = host
            .account_facts(AccountFactsQuery {
                provider_id: None,
                cursor,
                limit: 200,
            })
            .await?;
        for account in page.accounts {
            accounts.push(json!({
                "id": account.account_id,
                "name": account.name,
                "email": account.email,
                "provider": account.provider_id,
                "enabled": account.enabled,
            }));
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    Ok(json!({"keys":keys, "accounts":accounts}))
}
