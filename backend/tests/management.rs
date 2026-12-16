//! 验证宿主看到的管理接口和页面资源

mod cache;
mod health;
mod probe;
mod support;

use gateway_plugin_sdk::Stage;
use serde_json::{Value, json};
use support::Peer;

#[tokio::test]
async fn models_are_listed_for_the_selected_key_and_protocol() {
    let mut peer = Peer::start().await;
    peer.api("POST", "api/models", Some(json!({"clientKeyId":"key-2"})))
        .await;
    let (id, params, payload) = peer.callback("host.models.list").await;
    assert_eq!(
        params,
        json!({"client_key_id":"key-2", "protocol":"openai", "client_version":concat!("cpr-account-probe/", env!("CARGO_PKG_VERSION"))})
    );
    assert!(payload.is_empty());
    peer.answer(id, json!({"models":["m2","m1"]}), vec![]).await;
    assert_eq!(
        peer.api_result().await,
        (200, json!({"models":["m2","m1"]}))
    );
}

#[tokio::test]
async fn catalog_failures_return_the_host_message() {
    let mut peer = Peer::start().await;
    for (method, path, body, callback) in [
        ("GET", "api/options", None, "host.keys.list"),
        (
            "POST",
            "api/models",
            Some(json!({"clientKeyId":"k"})),
            "host.models.list",
        ),
    ] {
        peer.api(method, path, body).await;
        let (id, _, _) = peer.callback(callback).await;
        peer.reject(id, "access denied").await;
        assert_eq!(
            peer.api_result().await,
            (502, json!({"error":"读取宿主目录失败：access denied"}))
        );
    }
}

#[tokio::test]
async fn options_follow_both_cursors_and_return_only_page_fields_in_host_order() {
    let mut peer = Peer::start().await;
    peer.api("GET", "api/options", None).await;
    for (cursor, next, key, enabled) in [
        (None, Some("keys2"), "k2", false),
        (Some("keys2"), None, "k1", true),
    ] {
        let (id, params, _) = peer.callback("host.keys.list").await;
        assert_eq!(params["cursor"], json!(cursor));
        peer.answer(
            id,
            json!({"keys":[{"id":key,"name":"Key","enabled":enabled}],"next_cursor":next}),
            vec![],
        )
        .await;
    }
    for (cursor, next, account, mail) in [
        (None, Some("accounts2"), "a2", None),
        (Some("accounts2"), None, "a1", Some("demo@example.org")),
    ] {
        let (id, _, payload) = peer.callback("host.data.accounts.list").await;
        let params: Value = serde_json::from_slice(&payload).unwrap();
        assert_eq!(
            params,
            json!({"cursor":cursor,"provider_id":null,"limit":200})
        );
        let page = json!({
            "schema_version": 1,
            "accounts": [{"account_id": account, "provider_id": "openai", "name": "账号", "email": mail,
                "group_ids": ["g"], "enabled": false, "updated_at_ms": 0}],
            "next_cursor": next,
        });
        peer.answer(id, json!({}), serde_json::to_vec(&page).unwrap())
            .await;
    }
    assert_eq!(
        peer.api_result().await,
        (
            200,
            json!({
                "keys": [
                    {"id":"k2","name":"Key","enabled":false},
                    {"id":"k1","name":"Key","enabled":true}
                ],
                "accounts": [
                    {"id":"a2","provider":"openai","name":"账号","email":null,"enabled":false},
                    {"id":"a1","provider":"openai","name":"账号","email":"demo@example.org","enabled":false}
                ]
            })
        )
    );
}

#[tokio::test]
async fn invalid_requests_return_json_errors_before_any_host_call() {
    let mut peer = Peer::start().await;
    let valid = json!({"clientKeyId":"k","accountId":"a","model":"m","prompt":"p"});
    let mut cases = vec![
        ("POST", "api/models", Some(json!(["k"])), 400),
        ("POST", "api/models", Some(json!({"clientKeyId":""})), 400),
        (
            "POST",
            "api/models",
            Some(json!({"clientKeyId":"k","other":1})),
            400,
        ),
        ("POST", "api/models", None, 400),
        ("POST", "api/cache", Some(json!({"days":1})), 400),
        (
            "POST",
            "api/cache",
            Some(json!({"accountIds":["a"],"days":"1"})),
            400,
        ),
        ("GET", "api/options", Some(json!({})), 400),
        ("POST", "api/other", None, 404),
        ("GET", "api/probe", None, 404),
    ];
    for field in ["clientKeyId", "accountId", "model", "prompt"] {
        let mut empty = valid.clone();
        empty[field] = json!("");
        let mut missing = valid.clone();
        missing.as_object_mut().unwrap().remove(field);
        for bad in [empty, missing] {
            cases.push(("POST", "api/probe", Some(bad), 400));
        }
    }
    for effort in [json!(""), json!(3)] {
        let mut invalid = valid.clone();
        invalid["reasoningEffort"] = effort;
        cases.push(("POST", "api/probe", Some(invalid), 400));
    }
    let mut extra = valid;
    extra["other"] = json!(1);
    cases.push(("POST", "api/probe", Some(extra), 400));
    for (method, path, body, expected) in cases {
        peer.api(method, path, body).await;
        let (status, error) = peer.api_result().await;
        assert_eq!(status, expected);
        assert_eq!(error.as_object().unwrap().len(), 1);
        assert!(
            error["error"]
                .as_str()
                .is_some_and(|s| !s.is_empty() && !s.ends_with('。'))
        );
    }
    peer.start_call(
        "management.handle",
        Stage::Management,
        json!({"method":"POST","path":"api/probe","query":"","content_type":"application/json"}),
        b"{".to_vec(),
    )
    .await;
    assert_eq!(peer.api_result().await.0, 400);
}

#[tokio::test]
async fn registration_matches_page_routes_and_manifest_resources() {
    let mut peer = Peer::start().await;
    let frame = peer
        .call(
            "management.register",
            Stage::Registration,
            json!({}),
            vec![],
        )
        .await;
    let registration: Value = serde_json::from_slice(&frame.payload).unwrap();
    let manifest: Value = serde_json::from_slice(include_bytes!("../../plugin.json")).unwrap();
    let resources: Vec<_> = registration["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            assert_ne!(r["public"], true);
            r["path"].as_str().unwrap()
        })
        .collect();
    assert_eq!(
        resources.len(),
        manifest["resources"].as_object().unwrap().len()
    );
    for path in manifest["resources"].as_object().unwrap().keys() {
        assert!(resources.contains(&path.as_str()));
    }
    let routes = registration["routes"].as_array().unwrap();
    assert_eq!(routes.len(), 5);
    for (method, path) in [
        ("GET", "api/options"),
        ("GET", "api/health"),
        ("POST", "api/cache"),
        ("POST", "api/models"),
        ("POST", "api/probe"),
    ] {
        let route = routes.iter().find(|r| r["path"] == path).unwrap();
        assert_eq!(route["method"], method);
        assert_eq!(route["response_content_types"], json!(["application/json"]));
        if method == "POST" {
            assert_eq!(route["request_content_types"], json!(["application/json"]));
        }
    }
    let pages = registration["pages"].as_array().unwrap();
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0]["id"], "account-probe");
    assert_eq!(pages[0]["title"], manifest["displayName"]);
    assert_eq!(pages[0]["description"], manifest["description"]);
    assert_eq!(pages[0]["entry"], "web/index.html");
}
