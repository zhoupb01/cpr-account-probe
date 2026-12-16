mod probe;
pub(crate) use probe::{ProbeMarker, event_type};
#[cfg(test)]
mod tests;

use gateway_plugin_sdk::call::middleware::MiddlewareHeader;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub(crate) const PROVIDER: &str = "openai";
pub(crate) const HTTP: &str = "http_sse";
pub(crate) const METADATA: &str = "codex.response.metadata";
const MODELS: [&str; 2] = ["gpt-6.2-sol", "gpt-6.3-astra"];
const HOUR_MS: u64 = 3_600_000;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Marker {
    Present,
    Missing,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Account {
    miss_streak: u64,
    last_present_ms: Option<u64>,
    last_missing_ms: Option<u64>,
    missing_since_ms: Option<u64>,
    last_model: String,
    last_checked_ms: u64,
}

impl Account {
    fn recent_miss(&self, now: u64) -> bool {
        self.last_missing_ms
            .is_some_and(|last| now <= last + HOUR_MS)
    }

    pub(crate) fn status(&self, now: u64) -> &'static str {
        if self.miss_streak >= 3 {
            "missing"
        } else if self.recent_miss(now) {
            "mixed"
        } else {
            "ok"
        }
    }

    pub(crate) fn record(&mut self, model: &str, marker: Marker, now: u64) {
        self.last_checked_ms = now;
        model.clone_into(&mut self.last_model);
        match marker {
            Marker::Present => {
                self.miss_streak = 0;
                self.last_present_ms = Some(now);
            }
            Marker::Missing => {
                if !self.recent_miss(now) {
                    self.missing_since_ms = Some(now);
                }
                self.miss_streak += 1;
                self.last_missing_ms = Some(now);
            }
        }
    }
}

pub(crate) fn watched(model: Option<&str>) -> Option<&'static str> {
    MODELS.into_iter().find(|name| Some(*name) == model)
}

fn marker<'a>(mut names: impl Iterator<Item = &'a str>) -> Marker {
    if names.any(|name| name.eq_ignore_ascii_case("x-codex-safety-buffering-enabled")) {
        Marker::Present
    } else {
        Marker::Missing
    }
}

pub(crate) fn websocket_marker(data: &Value) -> Marker {
    match data["headers"].as_object() {
        Some(headers) => marker(headers.keys().map(String::as_str)),
        None => Marker::Missing,
    }
}

pub(crate) fn header_marker(headers: &[MiddlewareHeader]) -> Marker {
    marker(headers.iter().map(|header| header.name.as_str()))
}
