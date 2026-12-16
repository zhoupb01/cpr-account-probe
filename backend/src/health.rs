//! 每个账号的健康标记和最后使用时间

use crate::{
    marker::{Account, Marker},
    store::Store,
};
use gateway_plugin_sdk::client::HostClient;
use serde_json::{Value, json};

pub(crate) struct Health {
    markers: Store<Account>,
    last_used: Store<u64>,
    now: fn() -> u64,
}

impl Health {
    pub(crate) fn new(now: fn() -> u64) -> Self {
        Self {
            markers: Store::new("marker_health"),
            last_used: Store::new("last_used"),
            now,
        }
    }

    pub(crate) fn now(&self) -> u64 {
        (self.now)()
    }

    pub(crate) fn record(&self, id: &str, model: &str, marker: Marker) {
        let now = (self.now)();
        self.markers.update(id, |account| {
            let before = account.status(now);
            account.record(model, marker, now);
            account.status(now) != before
        });
    }

    // 完成事件不保证按顺序到
    pub(crate) fn used(&self, id: &str, at: u64) {
        self.last_used.update(id, |last| {
            *last = at.max(*last);
            false
        });
    }

    pub(crate) fn used_now(&self, id: &str) {
        self.used(id, (self.now)());
    }

    pub(crate) fn report(&self) -> Value {
        let now = (self.now)();
        let rows: Vec<_> = self
            .markers
            .ledger()
            .accounts
            .iter()
            .map(|(id, account)| {
                let mut row = json!(account);
                row["accountId"] = json!(id);
                row["status"] = json!(account.status(now));
                row
            })
            .collect();
        json!({"accounts":rows, "lastUsedMs":self.last_used.ledger().accounts})
    }

    pub(crate) async fn load(&self, host: &HostClient) {
        self.markers.load(host).await;
        self.last_used.load(host).await;
    }

    pub(crate) async fn save(&self, host: &HostClient) {
        let now = (self.now)();
        self.markers.save(host, now).await;
        self.last_used.save(host, now).await;
    }
}
