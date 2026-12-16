//! 验证一次指定账号的模型调用及其流式结果

mod marker;

use super::support::Peer;
use gateway_plugin_sdk::call::{
    host::ModelEventBatch,
    model::{ExecutionEvent, WireEvent, WirePayload},
};
use serde_json::{Value, json};
use tokio::time::{Duration, advance};

async fn start_probe(peer: &mut Peer) -> u64 {
    let prompt = " \n\t问：\"你好\"？\\n  ";
    peer.api(
        "POST",
        "api/probe",
        Some(json!({"clientKeyId":"key2","accountId":"acct8","model":"m3","prompt":prompt})),
    )
    .await;
    let (id, params, payload) = peer.callback("host.model.execute_stream").await;
    assert_eq!(
        params,
        json!({"client_key_id":"key2","account_id":"acct8","model":"m3","protocol":"openai","operation":"generate"})
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&payload).unwrap(),
        json!({"model":"m3","input":prompt,"stream":true})
    );
    id
}

#[tokio::test]
async fn reasoning_effort_is_forwarded_unchanged_and_upstream_can_reject_it() {
    let mut peer = Peer::start().await;
    let effort = " custom-level\t";
    peer.api(
        "POST",
        "api/probe",
        Some(json!({
            "clientKeyId": "k", "accountId": "a", "model": "m", "prompt": "p",
            "reasoningEffort": effort,
        })),
    )
    .await;
    let (id, _, payload) = peer.callback("host.model.execute_stream").await;
    assert_eq!(
        serde_json::from_slice::<Value>(&payload).unwrap(),
        json!({
            "model": "m", "input": "p", "stream": true, "reasoning": {"effort": effort},
        })
    );
    peer.reject(id, "unsupported effort").await;
    let (status, body) = peer.api_result().await;
    assert_eq!(status, 200);
    assert_eq!(body["error"], "unsupported effort");
}

async fn open_stream(peer: &mut Peer) {
    let id = start_probe(peer).await;
    peer.answer(id, json!({"request_id":"r","stream":"s8"}), vec![])
        .await;
}

async fn next_read(peer: &mut Peer) -> u64 {
    let (id, params, _) = peer.callback("host.model.stream_read").await;
    assert_eq!(params["stream"], "s8");
    id
}

async fn events(peer: &mut Peer, id: u64, data: Vec<Value>) {
    let events: Vec<_> = data
        .into_iter()
        .map(|data| {
            ExecutionEvent::wire(WireEvent {
                protocol: "openai".into(),
                payload: WirePayload::Json {
                    event: None,
                    data,
                    id: None,
                    retry: None,
                    raw_sse: None,
                },
            })
        })
        .collect();
    let count = events.len();
    peer.answer(
        id,
        json!({"events":count,"end":false}),
        ModelEventBatch { events }.encode().unwrap(),
    )
    .await;
}

// 请求发到上游后，返回结果前会先存最后使用时间
async fn used_result(peer: &mut Peer) -> (u64, Value) {
    let saved = peer.save_to("last_used", Value::Null, 1).await;
    assert_eq!(saved["value"], json!({"acct8":1797343643287_u64}));
    peer.api_result().await
}

async fn close_stream(peer: &mut Peer) {
    let (id, params, _) = peer.callback("host.model.stream_close").await;
    assert_eq!(params, json!({"stream":"s8"}));
    peer.answer(id, json!({}), vec![]).await;
}

#[tokio::test(start_paused = true)]
async fn event_failures_keep_the_provider_message() {
    for data in [
        json!({"type":"error","message":"provider unavailable"}),
        json!({"type":"error","error":{"message":"provider unavailable","code":"server_is_overloaded","headers":{"retry-after":"307"}}}),
        json!({"type":"response.failed","response":{"error":{"message":"provider unavailable","code":"server_error"}}}),
    ] {
        let mut peer = Peer::start().await;
        open_stream(&mut peer).await;
        let id = next_read(&mut peer).await;
        events(&mut peer, id, vec![data.clone()]).await;
        close_stream(&mut peer).await;
        assert_eq!(
            used_result(&mut peer).await,
            (
                200,
                json!({"accountId":"acct8","marker":null,"output":"","firstTokenMs":null,"totalMs":0,"error":"provider unavailable","rawResponse":data})
            )
        );
    }
}

#[tokio::test(start_paused = true)]
async fn execute_fault_is_a_probe_result() {
    let mut peer = Peer::start().await;
    let id = start_probe(&mut peer).await;
    peer.reject(id, "account outside key scope").await;
    assert_eq!(
        peer.api_result().await,
        (
            200,
            json!({"accountId":"acct8","marker":null,"output":"","firstTokenMs":null,"totalMs":0,"error":"account outside key scope","rawResponse":null})
        )
    );
}

#[tokio::test(start_paused = true)]
async fn read_fault_keeps_the_partial_answer() {
    let mut peer = Peer::start().await;
    open_stream(&mut peer).await;
    let id = next_read(&mut peer).await;
    events(
        &mut peer,
        id,
        vec![json!({"type":"response.output_text.delta","delta":"half"})],
    )
    .await;
    let id = next_read(&mut peer).await;
    peer.reject(id, "upstream disconnected").await;
    close_stream(&mut peer).await;
    assert_eq!(
        used_result(&mut peer).await,
        (
            200,
            json!({"accountId":"acct8","marker":null,"output":"half","firstTokenMs":0,"totalMs":0,"error":"upstream disconnected","rawResponse":null})
        )
    );
}

#[tokio::test(start_paused = true)]
async fn deadline_covers_execute_and_closes_pending_read_with_partial_output() {
    let mut peer = Peer::start().await;
    let id = start_probe(&mut peer).await;
    advance(Duration::from_secs(30)).await;
    peer.answer(id, json!({"request_id":"r","stream":"s8"}), vec![])
        .await;
    let id = next_read(&mut peer).await;
    events(
        &mut peer,
        id,
        vec![json!({"type":"response.output_text.delta","delta":"半"})],
    )
    .await;
    next_read(&mut peer).await;
    advance(Duration::from_secs(140)).await;
    close_stream(&mut peer).await;
    assert_eq!(
        used_result(&mut peer).await,
        (
            200,
            json!({"accountId":"acct8","marker":null,"output":"半","firstTokenMs":30000,"totalMs":170000,"error":"超过 170 秒没有结束","rawResponse":null})
        )
    );
}

#[tokio::test(start_paused = true)]
async fn deadline_also_stops_an_unanswered_execute() {
    let mut peer = Peer::start().await;
    start_probe(&mut peer).await;
    advance(Duration::from_secs(170)).await;
    assert_eq!(
        peer.api_result().await,
        (
            200,
            json!({"accountId":"acct8","marker":null,"output":"","firstTokenMs":null,"totalMs":170000,"error":"超过 170 秒没有结束","rawResponse":null})
        )
    );
}

async fn eof(peer: &mut Peer) {
    let id = next_read(peer).await;
    peer.answer(id, json!({"events":0,"end":true}), vec![])
        .await;
}

#[tokio::test(start_paused = true)]
async fn terminal_events_return_the_full_json_alongside_the_measured_answer() {
    for terminal in [
        json!({
            "type": "response.completed", "sequence_number": 9,
            "response": {
                "model": "m3-snapshot", "service_tier": "default",
                "usage": {
                    "input_tokens": 202, "output_tokens": 769,
                    "output_tokens_details": {"reasoning_tokens": 516}, "total_tokens": 971
                }
            }
        }),
        json!({
            "type": "response.incomplete", "sequence_number": 7,
            "response": {"status": "incomplete", "incomplete_details": {"reason": "max_output_tokens"}}
        }),
    ] {
        let mut peer = Peer::start().await;
        open_stream(&mut peer).await;
        let id = next_read(&mut peer).await;
        advance(Duration::from_millis(8)).await;
        events(
            &mut peer,
            id,
            vec![json!({"type":"response.output_text.delta","delta":"answer"})],
        )
        .await;
        let id = next_read(&mut peer).await;
        advance(Duration::from_millis(12)).await;
        events(&mut peer, id, vec![terminal.clone()]).await;
        eof(&mut peer).await;
        assert_eq!(
            used_result(&mut peer).await,
            (
                200,
                json!({
                    "accountId": "acct8", "marker": null, "output": "answer", "firstTokenMs": 8, "totalMs": 20,
                    "error": null, "rawResponse": terminal
                })
            )
        );
    }
}

#[tokio::test(start_paused = true)]
async fn pinned_request_measures_only_nonempty_text_and_keeps_delta_order() {
    let mut peer = Peer::start().await;
    open_stream(&mut peer).await;
    let id = next_read(&mut peer).await;
    advance(Duration::from_millis(12)).await;
    events(
        &mut peer,
        id,
        vec![
            json!({"type":"response.reasoning_text.delta","delta":"skip"}),
            json!({"type":"response.output_text.delta","delta":""}),
        ],
    )
    .await;
    let id = next_read(&mut peer).await;
    advance(Duration::from_millis(8)).await;
    events(
        &mut peer,
        id,
        vec![
            json!({"type":"response.output_text.delta","delta":" 一"}),
            json!({"type":"response.output_text.delta","delta":"\n"}),
        ],
    )
    .await;
    let id = next_read(&mut peer).await;
    advance(Duration::from_millis(23)).await;
    events(
        &mut peer,
        id,
        vec![json!({"type":"response.output_text.delta","delta":"二"})],
    )
    .await;
    eof(&mut peer).await;
    assert_eq!(
        used_result(&mut peer).await,
        (
            200,
            json!({"accountId":"acct8","marker":null,"output":" 一\n二","firstTokenMs":20,"totalMs":43,"error":null,"rawResponse":null})
        )
    );
}

#[tokio::test(start_paused = true)]
async fn a_read_fault_counts_as_used_only_after_the_request_was_sent() {
    use gateway_plugin_sdk::{ErrorCode, Frame, Message, PluginFault, SendState};
    for (send_state, used) in [
        (SendState::NotSent, json!({})),
        (SendState::Sent, json!({"acct8":1797343643287_u64})),
    ] {
        let mut peer = Peer::start().await;
        open_stream(&mut peer).await;
        let id = next_read(&mut peer).await;
        let mut error = PluginFault::new(ErrorCode::Upstream, "busy");
        error.send_state = send_state;
        peer.send(Frame::control(Message::Error { id, error }))
            .await;
        close_stream(&mut peer).await;
        if send_state == SendState::Sent {
            used_result(&mut peer).await;
        } else {
            peer.api_result().await;
        }
        peer.api("GET", "api/health", None).await;
        assert_eq!(peer.api_result().await.1["lastUsedMs"], used);
    }
}
