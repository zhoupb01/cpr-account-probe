use crate::{
    health::Health,
    marker::{HTTP, METADATA, PROVIDER, header_marker, watched, websocket_marker},
};
use gateway_plugin_sdk::{
    PluginFault, SendState,
    call::{
        middleware::MiddlewareMount,
        observation::{Event, RequestCompleted, WebSocketResponse},
    },
    client::{Empty, HostClient, MiddlewareResponse, RequestCall, TypedCall, TypedReply},
};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

struct Attempt {
    request: String,
    index: u32,
    model: Option<&'static str>,
    http_account: Option<String>,
}

pub(crate) struct Listener {
    pub(crate) health: Health,
    attempts: Mutex<VecDeque<Attempt>>,
}

impl Listener {
    pub(crate) fn new(now: fn() -> u64) -> Self {
        Self {
            health: Health::new(now),
            attempts: Mutex::default(),
        }
    }

    pub(crate) async fn middleware(
        self: Arc<Self>,
        call: RequestCall,
    ) -> Result<MiddlewareResponse, PluginFault> {
        match call.request.head.mount {
            MiddlewareMount::Request => self.request(call).await,
            MiddlewareMount::Attempt => self.attempt(call).await,
        }
    }

    // 上游响应头只在 request 层可见，账号和模型只在 attempt 层可见，用请求 ID 拼起来
    async fn request(&self, call: RequestCall) -> Result<MiddlewareResponse, PluginFault> {
        let id = call.request.head.request_id.clone();
        let response = call.next.run(call.request).await?;
        let last = self
            .attempts
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|a| a.request == id)
            .and_then(|a| a.model.zip(a.http_account.clone()));
        if let Some((model, account)) = last
            && (200..300).contains(&response.status)
        {
            let result = header_marker(&response.headers);
            self.health.record(&account, model, result);
        }
        Ok(response)
    }

    async fn attempt(&self, call: RequestCall) -> Result<MiddlewareResponse, PluginFault> {
        let head = &call.request.head;
        let id = head.request_id.clone();
        let index = head.attempt_index.unwrap();
        let model =
            watched(head.model.as_deref()).filter(|_| head.provider.as_deref() == Some(PROVIDER));
        {
            let mut attempts = self.attempts.lock().unwrap();
            if attempts.len() == 4096 {
                attempts.pop_front();
            }
            attempts.push_back(Attempt {
                request: id.clone(),
                index,
                model,
                http_account: None,
            });
        }
        let response = call.next.run(call.request).await?;
        // WebSocket 临时改走 HTTP 时这里仍是 websocket，分不清就不记
        if let Some(meta) = &response.metadata
            && meta.transport == HTTP
            && let Some(attempt) = self
                .attempts
                .lock()
                .unwrap()
                .iter_mut()
                .rev()
                .find(|a| a.index == index && a.request == id)
        {
            attempt.http_account = Some(meta.provider_account_id.clone());
        }
        Ok(response)
    }

    pub(crate) async fn observe(
        self: Arc<Self>,
        call: TypedCall<Event>,
    ) -> Result<TypedReply<Empty>, PluginFault> {
        match call.request {
            Event::RequestCompleted(event) => self.completed(&call.host, *event).await,
            Event::WebSocketResponse(event) => {
                self.websocket(&call.host, *event, &call.payload).await;
            }
        }
        Ok(TypedReply::new(Empty {}))
    }

    async fn completed(&self, host: &HostClient, event: RequestCompleted) {
        if event.provider.as_deref() != Some(PROVIDER)
            || event.terminal.send_state == SendState::NotSent
        {
            return;
        }
        let Some(id) = event.account_id else {
            return;
        };
        self.health.load(host).await;
        self.health.used(&id, event.completed_at_ms);
        self.health.save(host).await;
    }

    async fn websocket(&self, host: &HostClient, event: WebSocketResponse, payload: &[u8]) {
        if event.event_type.as_deref() != Some(METADATA) || event.provider != PROVIDER {
            return;
        }
        // 同一轮可能有多条 metadata，不能在第一次命中后删除
        let model = self
            .attempts
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|a| a.index == event.attempt_index && a.request == event.request_id)
            .and_then(|a| a.model);
        self.health.load(host).await;
        if let Some(model) = model
            && let Some(id) = event.account_id
            && let Ok(data) = serde_json::from_slice(payload)
        {
            self.health.record(&id, model, websocket_marker(&data));
        }
        self.health.save(host).await;
    }
}
