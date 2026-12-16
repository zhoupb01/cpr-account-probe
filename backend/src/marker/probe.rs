//! 模型和标记可能分属不同事件，收齐后每次测试只记一次
//! 宿主不把 HTTP 响应头交给发起请求的插件，走 HTTP 的测试看不到标记

use super::{METADATA, Marker, watched, websocket_marker};
use gateway_plugin_sdk::call::model::{CanonicalEvent, ExecutionEvent, WirePayload};
use serde_json::Value;

pub(crate) fn event_type<'a>(name: Option<&'a str>, data: &'a Value) -> Option<&'a str> {
    data["type"].as_str().or(name)
}

#[derive(Default)]
pub(crate) struct ProbeMarker {
    model: Option<String>,
    response_model: Option<String>,
    http: bool,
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
        match event.wire.as_ref().map(|wire| &wire.payload) {
            Some(WirePayload::WebSocket {
                data: None,
                message,
                event,
            }) => {
                if let Ok(data) = serde_json::from_slice::<Value>(message) {
                    self.wire(event_type(event.as_deref(), &data), &data);
                }
            }
            Some(WirePayload::Json { .. }) => self.http = true,
            _ => (),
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

    // 内层为空表示走了 HTTP，看不到标记
    pub(crate) fn result(self) -> Option<(&'static str, Option<Marker>)> {
        let model = watched(self.model.or(self.response_model).as_deref())?;
        (self.http || self.websocket.is_some()).then_some((model, self.websocket))
    }
}
