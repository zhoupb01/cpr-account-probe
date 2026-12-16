//! 把一本按账号记的账存进宿主的一个命名空间
//! 宿主读写串行，等待回调时让中间件继续记账

use crate::host_calls::callback;
use gateway_plugin_sdk::{
    ErrorCode,
    call::host::{self, StateGetRequest, StateGetResult, StatePutRequest, StatePutResult},
    client::HostClient,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;
use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard},
};

const KEY: &str = "accounts";

#[derive(Default)]
pub(crate) struct Ledger<T> {
    pub(crate) accounts: BTreeMap<String, T>,
    revision: u64,
    urgent_revision: u64,
}

#[derive(Default)]
struct Storage {
    loaded: bool,
    version: Option<u64>,
    saved_revision: u64,
    saved_ms: Option<u64>,
}

pub(crate) struct Store<T> {
    namespace: &'static str,
    ledger: Mutex<Ledger<T>>,
    storage: tokio::sync::Mutex<Storage>,
}

impl<T: Default + Serialize + DeserializeOwned> Store<T> {
    pub(crate) fn new(namespace: &'static str) -> Self {
        Self {
            namespace,
            ledger: Mutex::default(),
            storage: tokio::sync::Mutex::default(),
        }
    }

    pub(crate) fn ledger(&self) -> MutexGuard<'_, Ledger<T>> {
        self.ledger.lock().unwrap()
    }

    // change 返回 true 表示下次保存不等一分钟
    pub(crate) fn update(&self, id: &str, change: impl FnOnce(&mut T) -> bool) {
        let mut ledger = self.ledger();
        ledger.revision += 1;
        if change(ledger.accounts.entry(id.to_owned()).or_default()) {
            ledger.urgent_revision = ledger.revision;
        }
    }

    pub(crate) async fn load(&self, host: &HostClient) {
        let mut storage = self.storage.lock().await;
        if !storage.loaded {
            self.read(host, &mut storage).await;
        }
    }

    async fn read(&self, host: &HostClient, storage: &mut Storage) {
        let request = StateGetRequest {
            namespace: self.namespace.into(),
            key: KEY.into(),
        };
        let Ok((result, _)) =
            callback::<StateGetResult>(host, host::STATE_GET, request, vec![]).await
        else {
            return;
        };
        storage.version = result.record.as_ref().map(|r| r.version);
        if let Some(record) = result.record {
            let Ok(accounts) = serde_json::from_value::<BTreeMap<String, T>>(record.value) else {
                return;
            };
            let mut ledger = self.ledger();
            for (id, account) in accounts {
                ledger.accounts.entry(id).or_insert(account);
            }
        }
        storage.loaded = true;
    }

    pub(crate) async fn save(&self, host: &HostClient, now: u64) {
        let mut storage = self.storage.lock().await;
        if !storage.loaded {
            return;
        }
        let (revision, value) = {
            let ledger = self.ledger();
            if ledger.revision == storage.saved_revision
                || (ledger.urgent_revision <= storage.saved_revision
                    && storage.saved_ms.is_some_and(|last| now < last + 60_000))
            {
                return;
            }
            (ledger.revision, json!(ledger.accounts))
        };
        let request = StatePutRequest {
            namespace: self.namespace.into(),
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
