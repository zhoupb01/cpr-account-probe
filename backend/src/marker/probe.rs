//! 模型和标记可能分属不同事件，收齐后每次测试只记一次

use super::{HTTP, METADATA, Marker, header_marker, watched, websocket_marker};
use gateway_plugin_sdk::call::model::{CanonicalEvent, ExecutionEvent, WirePayload};
use serde_json::Value;

pub(crate) fn event_type<'a>(name: Option<&'a str>, data: &'a Value) -> Option<&'a str> {
    data["type"].as_str().or(name)
}

#[derive(Default)]
pub(crate) struct ProbeMarker {
    model: Option<String>,
    response_model: Option<String>,
    http: Option<Marker>,
    websocket: Option<Marker>,
}

impl ProbeMarker {
    pub(crate) fn observe(&mut self, event: &ExecutionEvent) {
        for fact in &event.facts {
            if let CanonicalEvent::Started {
                model: Some(model), ..
            }
            | CanonicalEvent::Completed {
                model: Some(model), ..
            } = fact
            {
                self.model = Some(model.clone());
            }
        }
        if let Some(response) = event
            .host
            .as_ref()
            .and_then(|facts| facts.observation.as_ref())
            && response.transport == HTTP
            && response.status_code == Some(200)
        {
            self.http = Some(header_marker(&response.client_headers));
        }
        if let Some(wire) = &event.wire
            && let WirePayload::WebSocket {
                data: None,
                message,
                event,
            } = &wire.payload
            && let Ok(data) = serde_json::from_slice::<Value>(message)
        {
            self.wire(event_type(event.as_deref(), &data), &data);
        }
    }

    pub(crate) fn wire(&mut self, name: Option<&str>, data: &Value) {
        if let Some(model) = data["response"]["model"]
            .as_str()
            .or_else(|| data["model"].as_str())
        {
            self.response_model = Some(model.to_owned());
        }
        if name == Some(METADATA) {
            self.websocket = Some(websocket_marker(data));
        }
    }

    pub(crate) fn result(self) -> Option<(&'static str, Marker)> {
        let model = self.model.or(self.response_model);
        Some((watched(model.as_deref())?, self.http.or(self.websocket)?))
    }
}
