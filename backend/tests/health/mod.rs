use super::support::Peer;
use gateway_plugin_sdk::{Message, Stage};
use serde_json::{Value, json};

const SOL: &str = "gpt-6.2-sol";
const ASTRA: &str = "gpt-6.3-astra";

async fn begin(peer: &mut Peer, stage: Stage, head: Value) -> u64 {
    let mut params = json!({
        "body_omitted":true,"settings_sources":null,"request_id":"request","client_key_id":"k",
        "account_group_ids":[],"operation":"generate","protocol":"openai",
        "endpoint":"/v1/responses","transport":"http_sse"
    });
    params
        .as_object_mut()
        .unwrap()
        .extend(head.as_object().unwrap().clone());
    peer.start_call("middleware.handle", stage, params, vec![])
        .await;
    let (id, params, payload) = peer.callback("host.middleware.next").await;
    assert_eq!(params, json!({"body":"preserve","header_mutations":[]}));
    assert!(payload.is_empty());
    id
}

async fn begin_attempt(peer: &mut Peer, index: u32, provider: &str, model: &str) -> u64 {
    let head = json!({
        "mount":"attempt","attempt_index":index,"provider":provider,"model":model,"account_id":"acct_x"
    });
    begin(peer, Stage::Attempt, head).await
}

// 返回原样转交的响应，不读正文、不改头
async fn pass_through(peer: &mut Peer, next: u64, metadata: Value, status: u16, headers: Value) {
    let body = json!({"handle":"opaque","framing":"sse_event"});
    let mut response = json!({
        "response":"original","protocol":"openai","status":status,"headers":headers,"body":body
    });
    if !metadata.is_null() {
        response["metadata"] = metadata;
    }
    peer.answer(next, response, vec![]).await;
    let Message::Result { result, .. } = peer.receive().await.message else {
        unreachable!()
    };
    assert_eq!(
        result,
        json!({"response":"original","header_mutations":[],
        "body":{"kind":"pass_through","body":body}})
    );
    assert!(matches!(
        peer.receive().await.message,
        Message::End { error: None, .. }
    ));
}

// 宿主在 attempt 层固定给 200 和空响应头
async fn attempt_from(peer: &mut Peer, index: u32, provider: &str, model: &str, transport: &str) {
    let next = begin_attempt(peer, index, provider, model).await;
    let metadata = json!({
        "provider":provider,"provider_account_id":"acct_x","transport":transport,"upstream_model":model
    });
    pass_through(peer, next, metadata, 200, json!([])).await;
}

async fn attempt(peer: &mut Peer, index: u32, model: &str, transport: &str) {
    attempt_from(peer, index, "openai", model, transport).await;
}

async fn begin_request(peer: &mut Peer) -> u64 {
    begin(
        peer,
        Stage::Request,
        json!({"mount":"request","model":ASTRA}),
    )
    .await
}

fn marked() -> Value {
    json!([{"name":"X-Codex-Safety-Buffering-Enabled","value":[48]}])
}

#[tokio::test]
async fn http_joins_request_headers_with_the_attempt_account_and_passes_the_response_through() {
    let mut peer = Peer::start().await;
    let next = begin_request(&mut peer).await;
    attempt(&mut peer, 1, ASTRA, "http_sse").await;
    pass_through(&mut peer, next, Value::Null, 200, marked()).await;
    peer.api("GET", "api/health", None).await;
    peer.save_state(Value::Null, 1).await;
    assert_eq!(
        peer.api_result().await,
        (
            200,
            json!({"accounts":[{
                "accountId":"acct_x","status":"ok","missStreak":0,"lastPresentMs":1797343643287_u64,
                "lastMissingMs":null,"missingSinceMs":null,"lastModel":ASTRA,"lastCheckedMs":1797343643287_u64
            }],"lastUsedMs":{}})
        )
    );
    let next = begin_request(&mut peer).await;
    attempt(&mut peer, 1, SOL, "http_sse").await;
    let headers = json!([{"name":"x-codex-safety-buffering-faster-model","value":[49]}]);
    pass_through(&mut peer, next, Value::Null, 200, headers).await;
    peer.api("GET", "api/health", None).await;
    peer.save_state(json!(1), 2).await;
    let row = &peer.api_result().await.1["accounts"][0];
    assert_eq!(row["status"], "mixed");
    assert_eq!(row["missStreak"], 1);
    assert_eq!(row["lastModel"], SOL);
}

#[tokio::test]
async fn http_ignores_failures_websocket_other_providers_and_a_last_attempt_on_another_model() {
    let mut peer = Peer::start().await;
    let review = "codex-auto-review";
    for (provider, model, transport, status) in [
        ("openai", ASTRA, "http_sse", 503),
        ("openai", ASTRA, "websocket", 200),
        ("openai", ASTRA, "http_json", 200),
        ("other", ASTRA, "http_sse", 200),
        ("openai", review, "http_sse", 200),
    ] {
        let next = begin_request(&mut peer).await;
        attempt(&mut peer, 1, ASTRA, "http_sse").await;
        attempt_from(&mut peer, 2, provider, model, transport).await;
        pass_through(&mut peer, next, Value::Null, status, json!([])).await;
    }
    peer.api("GET", "api/health", None).await;
    assert_eq!(
        peer.api_result().await.1,
        json!({"accounts":[],"lastUsedMs":{}})
    );
}

async fn observe(peer: &mut Peer, index: u32, event: &str, payload: Vec<u8>) {
    peer.start_call("observer.observe", Stage::Observation, json!({
        "event":"websocket_response","data":{
            "event_id":"e","request_id":"request","config_revision":1,"operation":"generate",
            "protocol":"openai","provider":"openai","attempt_index":index,"sequence":1,
            "payload_included":true,"requested_model":ASTRA,"account_id":"acct_x","event_type":event
        }
    }),payload).await;
}

async fn websocket(peer: &mut Peer, index: u32, headers: Value) {
    let event = "codex.response.metadata";
    observe(
        peer,
        index,
        event,
        serde_json::to_vec(&json!({"type":event,"headers":headers})).unwrap(),
    )
    .await;
}

#[tokio::test]
async fn websocket_uses_each_metadata_message_and_the_actual_attempt_model_only() {
    let mut peer = Peer::start().await;
    attempt(&mut peer, 1, SOL, "websocket").await;
    let review = "codex-auto-review";
    attempt(&mut peer, 2, review, "websocket").await;
    websocket(&mut peer, 2, json!({})).await;
    peer.result().await;
    observe(
        &mut peer,
        1,
        "response.output_text.delta",
        b"not json".to_vec(),
    )
    .await;
    peer.result().await;
    peer.api("GET", "api/health", None).await;
    assert_eq!(
        peer.api_result().await.1,
        json!({"accounts":[],"lastUsedMs":{}})
    );

    websocket(&mut peer, 1, json!({})).await;
    peer.save_state(Value::Null, 1).await;
    peer.result().await;
    peer.api("GET", "api/health", None).await;
    let row = &peer.api_result().await.1["accounts"][0];
    assert_eq!(row["missStreak"], 1);
    assert_eq!(row["lastModel"], SOL);
    websocket(
        &mut peer,
        1,
        json!({"X-CODEX-SAFETY-BUFFERING-ENABLED":false}),
    )
    .await;
    peer.result().await;
    peer.api("GET", "api/health", None).await;
    let row = &peer.api_result().await.1["accounts"][0];
    assert_eq!(row["missStreak"], 0);
    assert_eq!(row["status"], "mixed");
}

#[tokio::test]
async fn restart_restores_saved_accounts_and_preserves_earlier_in_memory_http_results() {
    let mut peer = Peer::cold().await;
    attempt(&mut peer, 1, ASTRA, "websocket").await;
    websocket(&mut peer, 1, json!({})).await;
    peer.load_state(Value::Null).await;
    let saved = peer.save_state(Value::Null, 1).await;
    peer.result().await;

    let mut restarted = Peer::cold().await;
    restarted.api("GET", "api/health", None).await;
    restarted.load_state(saved.clone()).await;
    assert_eq!(
        restarted.api_result().await.1,
        json!({"accounts":[{
            "accountId":"acct_x","status":"mixed","missStreak":1,"lastPresentMs":null,
            "lastMissingMs":1797343643287_u64,"missingSinceMs":1797343643287_u64,
            "lastModel":ASTRA,"lastCheckedMs":1797343643287_u64
        }],"lastUsedMs":{}})
    );

    let mut early = Peer::cold().await;
    let next = begin_request(&mut early).await;
    attempt(&mut early, 1, SOL, "http_sse").await;
    pass_through(&mut early, next, Value::Null, 200, marked()).await;
    early.api("GET", "api/health", None).await;
    early.load_state(saved).await;
    early.save_state(json!(1), 2).await;
    assert_eq!(early.api_result().await.1["accounts"][0]["status"], "ok");
}

#[tokio::test]
async fn same_status_saves_once_per_minute_but_the_third_miss_saves_immediately() {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static NOW: AtomicU64 = AtomicU64::new(100);
    let mut peer = Peer::with_clock(|| NOW.load(Relaxed)).await;
    attempt(&mut peer, 1, SOL, "websocket").await;
    websocket(&mut peer, 1, json!({})).await;
    peer.load_state(Value::Null).await;
    peer.save_state(Value::Null, 1).await;
    peer.result().await;
    websocket(&mut peer, 1, json!({})).await;
    peer.result().await;
    websocket(&mut peer, 1, json!({})).await;
    peer.save_state(json!(1), 2).await;
    peer.result().await;
    NOW.store(60_099, Relaxed);
    websocket(&mut peer, 1, json!({})).await;
    peer.result().await;
    NOW.store(60_100, Relaxed);
    websocket(&mut peer, 1, json!({})).await;
    let saved = peer.save_state(json!(2), 3).await;
    peer.result().await;
    assert_eq!(saved["value"]["acct_x"]["missStreak"], 5);
    assert!(saved["value"]["acct_x"].get("status").is_none());
}

#[tokio::test]
async fn failed_saves_keep_dirty_accounts_and_refresh_a_conflicting_version_for_next_time() {
    use gateway_plugin_sdk::{ErrorCode, Frame, PluginFault};
    let mut peer = Peer::start().await;
    attempt(&mut peer, 1, SOL, "websocket").await;
    websocket(&mut peer, 1, json!({})).await;
    let (id, _, _) = peer.callback("host.state.put").await;
    peer.reject(id, "write failed").await;
    peer.result().await;
    websocket(&mut peer, 1, json!({})).await;
    let (id, _, _) = peer.callback("host.state.put").await;
    peer.send(Frame::control(Message::Error {
        id,
        error: PluginFault::new(ErrorCode::Conflict, "version"),
    }))
    .await;
    let record = json!({"version":7,"schema_version":1,"value":{}});
    peer.load_from("marker_health", record).await;
    peer.result().await;
    websocket(&mut peer, 1, json!({})).await;
    let saved = peer.save_state(json!(7), 8).await;
    peer.result().await;
    assert_eq!(saved["value"]["acct_x"]["missStreak"], 3);
}

#[tokio::test]
async fn next_fault_is_returned_with_all_details() {
    use gateway_plugin_sdk::{ErrorCode, Frame, PluginFault, SendState};
    let mut peer = Peer::cold().await;
    let id = begin_attempt(&mut peer, 1, "openai", SOL).await;
    let fault = PluginFault {
        code: ErrorCode::Upstream,
        message: "busy".into(),
        send_state: SendState::Sent,
        http_status: Some(503),
        details: Some(json!({"code":"server_is_overloaded"})),
    };
    peer.send(Frame::control(Message::Error {
        id,
        error: fault.clone(),
    }))
    .await;
    let Message::Error { error, .. } = peer.receive().await.message else {
        panic!("预期上游错误")
    };
    assert_eq!(error, fault);
}

#[tokio::test]
async fn only_the_oldest_attempt_is_evicted_when_the_table_fills() {
    let mut peer = Peer::start().await;
    for index in 1..=4097 {
        attempt(&mut peer, index, SOL, "websocket").await;
    }
    websocket(&mut peer, 1, json!({})).await;
    peer.result().await;
    websocket(&mut peer, 2, json!({})).await;
    peer.save_state(Value::Null, 1).await;
    peer.result().await;
    websocket(&mut peer, 4097, json!({})).await;
    peer.result().await;
    peer.api("GET", "api/health", None).await;
    assert_eq!(peer.api_result().await.1["accounts"][0]["missStreak"], 2);
}

async fn completed(peer: &mut Peer, account: &str, provider: &str, send_state: &str, at: u64) {
    let params = json!({
        "event":"request_completed","data":{
            "event_id":"e","request_id":"request","config_revision":1,"operation":"generate",
            "account_id":account,"provider":provider,"upstream_model":"gpt-6.1-sol","completed_at_ms":at,
            "terminal":{"outcome":"failed","send_state":send_state,"attempt_count":1},"usage":{}
        }
    });
    peer.start_call("observer.observe", Stage::Observation, params, vec![])
        .await;
}

#[tokio::test]
async fn any_sent_openai_request_updates_last_used_and_survives_a_restart() {
    let mut peer = Peer::start().await;
    completed(&mut peer, "acct_x", "openai", "not_sent", 50).await;
    peer.result().await;
    completed(&mut peer, "acct_x", "xai", "sent", 60).await;
    peer.result().await;
    completed(&mut peer, "acct_x", "openai", "sent", 80).await;
    let saved = peer.save_to("last_used", Value::Null, 1).await;
    peer.result().await;
    assert_eq!(saved["value"], json!({"acct_x":80}));
    for (account, at) in [("acct_x", 70), ("acct_y", 90)] {
        completed(&mut peer, account, "openai", "ambiguous", at).await;
        peer.result().await;
    }
    peer.api("GET", "api/health", None).await;
    assert_eq!(
        peer.api_result().await.1,
        json!({"accounts":[],"lastUsedMs":{"acct_x":80,"acct_y":90}})
    );

    let mut restarted = Peer::cold().await;
    restarted.api("GET", "api/health", None).await;
    restarted.load_from("marker_health", Value::Null).await;
    restarted.load_from("last_used", saved).await;
    assert_eq!(
        restarted.api_result().await.1["lastUsedMs"],
        json!({"acct_x":80})
    );
}
