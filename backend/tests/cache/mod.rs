use super::support::Peer;
use serde_json::{Value, json};

const NOW: i64 = 1797343643287;
const DAY_MS: i64 = 86_400_000;

fn row(model: Option<&str>, requests: &str, input: Option<&str>, cached: Option<&str>) -> Value {
    let mut values = json!({"completed_request_count":requests});
    if let Some(input) = input {
        values["input_tokens"] = json!(input);
    }
    if let Some(cached) = cached {
        values["cached_input_tokens"] = json!(cached);
    }
    statistics(
        json!({"client_key_ref":null,"model":model,"routing_group_ref":null,"unassigned_contribution":false}),
        values,
    )
}

fn total() -> Value {
    statistics(
        Value::Null,
        json!({"completed_request_count":"999","input_tokens":"999","cached_input_tokens":"999"}),
    )
}

fn statistics(group: Value, values: Value) -> Value {
    json!({"kind":"statistics","value":{"group":group,"metrics":{
        "values":values,"native_request_count":"1","contribution_count":"0","native_token_samples":{},
        "contribution_token_samples":{},"costs":[],
        "cost_coverage":{"provider_reported":"0","calculated":"0","unavailable":"0"}}}})
}

fn batch(items: Vec<Value>, complete: bool) -> Value {
    json!({"observation":{"generated_at_ms":NOW,"analytics":null,"total_groups":null},
        "items":items,"complete":complete})
}

async fn query(peer: &mut Peer, account: &str, days: i64) -> u64 {
    let (id, params, payload) = peer.callback("host.usage.statistics.query").await;
    assert_eq!(params, json!({}));
    assert_eq!(
        serde_json::from_slice::<Value>(&payload).unwrap(),
        json!({
            "filter":{"records":{"start_ms":NOW - days * DAY_MS,"end_ms":NOW,"provider":null,"model":null,
                "account_ref":account,"client_key_ref":null},"routing_group_ref":null},
            "group_by":"model","batch_size":null
        })
    );
    id
}

async fn reply(peer: &mut Peer, id: u64, value: Value) {
    peer.answer(id, json!({}), serde_json::to_vec(&value).unwrap())
        .await;
}

#[tokio::test]
async fn cache_usage_is_read_per_account_across_batches_with_the_biggest_model_first() {
    let mut peer = Peer::start().await;
    peer.api(
        "POST",
        "api/cache",
        Some(json!({"accountIds":["a2","a1"],"days":7})),
    )
    .await;
    let id = query(&mut peer, "a2", 7).await;
    let first = batch(
        vec![total(), row(Some("small"), "2", Some("10"), Some("0"))],
        false,
    );
    reply(&mut peer, id, json!({"reader":"r","batch":first})).await;
    let (id, _, payload) = peer.callback("host.usage.read.next").await;
    assert_eq!(payload, br#"{"reader":"r"}"#);
    let last = batch(vec![row(Some("big"), "3", Some("100"), Some("90"))], true);
    reply(&mut peer, id, last).await;
    let id = query(&mut peer, "a1", 7).await;
    reply(
        &mut peer,
        id,
        json!({"reader":null,"batch":batch(vec![total()], true)}),
    )
    .await;
    assert_eq!(
        peer.api_result().await,
        (
            200,
            json!({"accounts":{
                "a1":[],
                "a2":[
                    {"model":"big","requests":3,"inputTokens":100,"cachedInputTokens":90},
                    {"model":"small","requests":2,"inputTokens":10,"cachedInputTokens":0}
                ]
            }})
        )
    );
}

#[tokio::test]
async fn usage_without_a_model_or_a_known_cache_count_is_not_reported_as_zero() {
    let mut peer = Peer::start().await;
    peer.api(
        "POST",
        "api/cache",
        Some(json!({"accountIds":["a"],"days":1})),
    )
    .await;
    let id = query(&mut peer, "a", 1).await;
    let items = vec![
        total(),
        row(None, "5", Some("50"), Some("5")),
        row(Some("unknown-cache"), "5", Some("50"), None),
        row(Some("unknown-input"), "5", None, None),
    ];
    reply(
        &mut peer,
        id,
        json!({"reader":null,"batch":batch(items, true)}),
    )
    .await;
    assert_eq!(peer.api_result().await, (200, json!({"accounts":{"a":[]}})));
}

#[tokio::test]
async fn a_failed_usage_read_returns_the_host_message() {
    let mut peer = Peer::start().await;
    peer.api(
        "POST",
        "api/cache",
        Some(json!({"accountIds":["a","b"],"days":1})),
    )
    .await;
    let id = query(&mut peer, "a", 1).await;
    peer.reject(id, "timeout").await;
    assert_eq!(
        peer.api_result().await,
        (502, json!({"error":"读取用量失败：timeout"}))
    );
}
