use super::{Peer, next_read, open_stream};
use gateway_plugin_sdk::call::{
    host::ModelEventBatch,
    middleware::MiddlewareHeader,
    model::{
        CanonicalEvent, ExecutionEvent,
        facts::{ExecutionFacts, ResponseObservation},
    },
};
use serde_json::{Value, json};

fn observation(transport: &str, headers: Vec<MiddlewareHeader>) -> ExecutionEvent {
    let mut observation = ResponseObservation::new(transport);
    observation.status_code = Some(200);
    observation.client_headers = headers;
    ExecutionEvent {
        host: Some(Box::new(ExecutionFacts {
            observation: Some(observation),
            ..Default::default()
        })),
        ..Default::default()
    }
}

fn started(model: &str) -> ExecutionEvent {
    ExecutionEvent::canonical(CanonicalEvent::Started {
        id: "r".into(),
        model: Some(model.into()),
    })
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
async fn repeated_http_observations_count_once_when_the_model_arrives_later() {
    let mut peer = Peer::start().await;
    open_stream(&mut peer).await;
    let missing = observation("http_sse", vec![]);
    finish(
        &mut peer,
        vec![missing.clone(), started("gpt-6.2-sol"), missing],
    )
    .await;
    peer.save_state(Value::Null, 1).await;
    assert_eq!(peer.api_result().await.1["marker"], "missing");
    peer.api("GET", "api/health", None).await;
    let row = &peer.api_result().await.1["accounts"][0];
    assert_eq!(row["accountId"], "acct8");
    assert_eq!(row["missStreak"], 1);
}

fn websocket(data: Value) -> ExecutionEvent {
    use gateway_plugin_sdk::call::model::{WireEvent, WirePayload};
    ExecutionEvent::wire(WireEvent {
        protocol: "openai".into(),
        payload: WirePayload::WebSocket {
            event: data["type"].as_str().map(str::to_owned),
            message: serde_json::to_vec(&data).unwrap(),
            data: Some(data),
        },
    })
}

#[tokio::test]
async fn websocket_uses_response_model_and_metadata_even_with_later_handshake_facts() {
    for (headers, expected) in [
        (json!({}), "missing"),
        (
            json!({"X-Codex-Safety-Buffering-Enabled":"false"}),
            "present",
        ),
    ] {
        let mut peer = Peer::start().await;
        open_stream(&mut peer).await;
        let metadata = websocket(json!({"type":"codex.response.metadata","headers":headers}));
        let terminal = json!({"type":"response.completed","response":{"model":"gpt-6.3-astra"}});
        finish(
            &mut peer,
            vec![
                metadata.clone(),
                metadata,
                observation("websocket", vec![]),
                websocket(terminal.clone()),
            ],
        )
        .await;
        peer.save_state(Value::Null, 1).await;
        let body = peer.api_result().await.1;
        assert_eq!(body["marker"], expected);
        assert_eq!(body["rawResponse"], terminal);
        peer.api("GET", "api/health", None).await;
        let row = &peer.api_result().await.1["accounts"][0];
        assert_eq!(row["missStreak"], if expected == "missing" { 1 } else { 0 });
    }
}

fn enabled() -> MiddlewareHeader {
    MiddlewareHeader {
        name: "X-Codex-Safety-Buffering-Enabled".into(),
        value: vec![],
    }
}

#[tokio::test]
async fn no_marker_for_handshake_alone_unknown_model_or_auto_review() {
    for events in [
        vec![
            started("gpt-6.3-astra"),
            observation("websocket", vec![enabled()]),
        ],
        vec![observation("http_sse", vec![enabled()])],
        vec![
            started("codex-auto-review"),
            observation("http_sse", vec![]),
            websocket(json!({"type":"response.completed","response":{"model":"gpt-6.3-astra"}})),
        ],
    ] {
        let mut peer = Peer::start().await;
        open_stream(&mut peer).await;
        finish(&mut peer, events).await;
        let body = peer.api_result().await.1;
        assert_eq!(body.get("marker"), Some(&Value::Null));
        peer.api("GET", "api/health", None).await;
        assert_eq!(peer.api_result().await.1, json!({"accounts":[]}));
    }
}

#[tokio::test]
async fn http_present_survives_a_save_failure() {
    let mut peer = Peer::start().await;
    open_stream(&mut peer).await;
    finish(
        &mut peer,
        vec![
            started("gpt-6.2-sol"),
            observation("http_sse", vec![enabled()]),
        ],
    )
    .await;
    let (id, _, _) = peer.callback("host.state.put").await;
    peer.reject(id, "write failed").await;
    assert_eq!(peer.api_result().await.1["marker"], "present");
    peer.api("GET", "api/health", None).await;
    peer.save_state(Value::Null, 1).await;
    let body = peer.api_result().await.1;
    assert_eq!(body["accounts"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn raw_websocket_metadata_without_a_parsed_view_is_still_a_message() {
    use gateway_plugin_sdk::call::model::{WireEvent, WirePayload};
    let mut peer = Peer::start().await;
    open_stream(&mut peer).await;
    let raw = ExecutionEvent::wire(WireEvent {
        protocol: "openai".into(),
        payload: WirePayload::WebSocket {
            event: None,
            data: None,
            message: br#"{"type":"codex.response.metadata","headers":{}}"#.to_vec(),
        },
    });
    finish(&mut peer, vec![raw, started("gpt-6.3-astra")]).await;
    peer.save_state(Value::Null, 1).await;
    assert_eq!(peer.api_result().await.1["marker"], "missing");
}
