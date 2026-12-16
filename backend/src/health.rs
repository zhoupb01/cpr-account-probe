//! 宿主读写串行，等待回调时让中间件继续记账

use crate::{
    host_calls::callback,
    marker::{Account, Marker},
};
use gateway_plugin_sdk::{
    ErrorCode,
    call::host::{self, StateGetRequest, StateGetResult, StatePutRequest, StatePutResult},
    client::HostClient,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Mutex};

const NAMESPACE: &str = "marker_health";
const KEY: &str = "accounts";

#[derive(Default)]
struct Ledger {
    accounts: BTreeMap<String, Account>,
    revision: u64,
    status_change: u64,
}

#[derive(Default)]
struct Storage {
    loaded: bool,
    version: Option<u64>,
    saved_revision: u64,
    saved_ms: Option<u64>,
}

pub(crate) struct Health {
    ledger: Mutex<Ledger>,
    storage: tokio::sync::Mutex<Storage>,
    now: fn() -> u64,
}

impl Health {
    pub(crate) fn new(now: fn() -> u64) -> Self {
        Self {
            ledger: Mutex::default(),
            storage: tokio::sync::Mutex::default(),
            now,
        }
    }

    pub(crate) fn record(&self, id: &str, model: &str, marker: Marker) {
        let now = (self.now)();
        let mut ledger = self.ledger.lock().unwrap();
        ledger.revision += 1;
        let account = ledger.accounts.entry(id.to_owned()).or_default();
        let before = account.status(now);
        account.record(model, marker, now);
        if account.status(now) != before {
            ledger.status_change = ledger.revision;
        }
    }

    pub(crate) fn report(&self) -> Value {
        let now = (self.now)();
        let ledger = self.ledger.lock().unwrap();
        let rows: Vec<_> = ledger
            .accounts
            .iter()
            .map(|(id, account)| {
                let mut row = json!(account);
                row["accountId"] = json!(id);
                row["status"] = json!(account.status(now));
                row
            })
            .collect();
        json!({"accounts":rows})
    }

    pub(crate) async fn load(&self, host: &HostClient) {
        let mut storage = self.storage.lock().await;
        if !storage.loaded {
            self.read(host, &mut storage).await;
        }
    }

    async fn read(&self, host: &HostClient, storage: &mut Storage) {
        let request = StateGetRequest {
            namespace: NAMESPACE.into(),
            key: KEY.into(),
        };
        let Ok((result, _)) =
            callback::<StateGetResult>(host, host::STATE_GET, request, vec![]).await
        else {
            return;
        };
        storage.version = result.record.as_ref().map(|r| r.version);
        if let Some(record) = result.record {
            let Ok(accounts) = serde_json::from_value::<BTreeMap<String, Account>>(record.value)
            else {
                return;
            };
            let mut ledger = self.ledger.lock().unwrap();
            for (id, account) in accounts {
                ledger.accounts.entry(id).or_insert(account);
            }
        }
        storage.loaded = true;
    }

    pub(crate) async fn save(&self, host: &HostClient) {
        let mut storage = self.storage.lock().await;
        if !storage.loaded {
            return;
        }
        let now = (self.now)();
        let (revision, value) = {
            let ledger = self.ledger.lock().unwrap();
            if ledger.revision == storage.saved_revision
                || (ledger.status_change <= storage.saved_revision
                    && storage.saved_ms.is_some_and(|last| now < last + 60_000))
            {
                return;
            }
            (ledger.revision, json!(ledger.accounts))
        };
        let request = StatePutRequest {
            namespace: NAMESPACE.into(),
            key: KEY.into(),
            value,
            expected_version: storage.version,
        };
        match callback::<StatePutResult>(host, host::STATE_PUT, request, vec![]).await {
            Ok((result, _)) => {
                storage.version = Some(result.version);
                // 回调期间新到的记录留给下次保存
                storage.saved_revision = revision;
                storage.saved_ms = Some(now);
            }
            Err(error) if error.code == ErrorCode::Conflict => {
                storage.loaded = false;
                self.read(host, &mut storage).await;
            }
            Err(_) => (),
        }
    }
}
