use super::{Peer, next_read, open_stream, used_result};
use gateway_plugin_sdk::call::{
    host::ModelEventBatch,
    model::{CanonicalEvent, ExecutionEvent, WireEvent, WirePayload},
};
use serde_json::{Value, json};

fn started(model: &str) -> ExecutionEvent {
    ExecutionEvent::canonical(CanonicalEvent::Started {
        id: "r".into(),
        model: Some(model.into()),
    })
}

fn wire(payload: WirePayload) -> ExecutionEvent {
    ExecutionEvent::wire(WireEvent {
        protocol: "openai".into(),
        payload,
    })
}

fn http(data: Value) -> ExecutionEvent {
    wire(WirePayload::Json {
        event: None,
        data,
        id: None,
        retry: None,
        raw_sse: None,
    })
}

fn websocket(data: Value) -> ExecutionEvent {
    wire(WirePayload::WebSocket {
        event: data["type"].as_str().map(str::to_owned),
        message: serde_json::to_vec(&data).unwrap(),
        data: Some(data),
    })
}

fn metadata(headers: Value) -> ExecutionEvent {
    websocket(json!({"type":"codex.response.metadata","headers":headers}))
}

async fn finish(peer: &mut Peer, events: Vec<ExecutionEvent>) {
    let id = next_read(peer).await;
    peer.answer(
        id,
        json!({"events":events.len(),"end":true}),
        ModelEventBatch { events }.encode().unwrap(),
    )
    .await;
}

#[tokio::test]
async fn http_hides_the_marker_but_still_updates_last_used() {
    let completed = |model| json!({"type":"response.completed","response":{"model":model}});
    for (events, expected) in [
        (
            vec![started("gpt-6.3-astra"), http(completed("gpt-6.3-astra"))],
            json!("hidden"),
        ),
        (vec![http(completed("gpt-6.2-sol"))], json!("hidden")),
        (vec![http(completed("gpt-6.1-sol"))], Value::Null),
    ] {
        let mut peer = Peer::start().await;
        open_stream(&mut peer).await;
        finish(&mut peer, events).await;
        assert_eq!(used_result(&mut peer).await.1["marker"], expected);
        peer.api("GET", "api/health", None).await;
        assert_eq!(
            peer.api_result().await.1,
            json!({"accounts":[],"lastUsedMs":{"acct8":1797343643287_u64}})
        );
    }
}

#[tokio::test]
async fn websocket_uses_response_model_and_counts_repeated_metadata_once() {
    for (headers, expected) in [
        (json!({}), "missing"),
        (
            json!({"X-Codex-Safety-Buffering-Enabled":"false"}),
            "present",
        ),
    ] {
        let mut peer = Peer::start().await;
        open_stream(&mut peer).await;
        let terminal = json!({"type":"response.completed","response":{"model":"gpt-6.3-astra"}});
        finish(
            &mut peer,
            vec![
                metadata(headers.clone()),
                metadata(headers),
                websocket(terminal.clone()),
            ],
        )
        .await;
        peer.save_state(Value::Null, 1).await;
        let body = used_result(&mut peer).await.1;
        assert_eq!(body["marker"], expected);
        assert_eq!(body["rawResponse"], terminal);
        peer.api("GET", "api/health", None).await;
        let row = &peer.api_result().await.1["accounts"][0];
        assert_eq!(row["accountId"], "acct8");
        assert_eq!(row["missStreak"], if expected == "missing" { 1 } else { 0 });
    }
}

#[tokio::test]
async fn no_marker_without_metadata_or_for_auto_review() {
    for events in [
        vec![started("gpt-6.3-astra")],
        vec![metadata(json!({}))],
        vec![
            started("codex-auto-review"),
            metadata(json!({})),
            websocket(json!({"type":"response.completed","response":{"model":"gpt-6.3-astra"}})),
        ],
    ] {
        let mut peer = Peer::start().await;
        open_stream(&mut peer).await;
        finish(&mut peer, events).await;
        let body = used_result(&mut peer).await.1;
        assert_eq!(body.get("marker"), Some(&Value::Null));
        peer.api("GET", "api/health", None).await;
        assert_eq!(peer.api_result().await.1["accounts"], json!([]));
    }
}

#[tokio::test]
async fn a_present_marker_survives_a_save_failure() {
    let mut peer = Peer::start().await;
    open_stream(&mut peer).await;
    let headers = json!({"x-codex-safety-buffering-enabled":"true"});
    finish(&mut peer, vec![started("gpt-6.2-sol"), metadata(headers)]).await;
    let (id, _, _) = peer.callback("host.state.put").await;
    peer.reject(id, "write failed").await;
    assert_eq!(used_result(&mut peer).await.1["marker"], "present");
    peer.api("GET", "api/health", None).await;
    peer.save_state(Value::Null, 1).await;
    let body = peer.api_result().await.1;
    assert_eq!(body["accounts"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn raw_websocket_metadata_without_a_parsed_view_is_still_a_message() {
    let mut peer = Peer::start().await;
    open_stream(&mut peer).await;
    let raw = wire(WirePayload::WebSocket {
        event: None,
        data: None,
        message: br#"{"type":"codex.response.metadata","headers":{}}"#.to_vec(),
    });
    finish(&mut peer, vec![raw, started("gpt-6.3-astra")]).await;
    peer.save_state(Value::Null, 1).await;
    assert_eq!(used_result(&mut peer).await.1["marker"], "missing");
}
