//! 解析页面发来的 JSON 并分派管理请求

mod cache;
mod options;
mod probe;
mod registration;
pub(crate) use registration::registration;

use crate::{health::Health, host_calls};
use gateway_plugin_sdk::{
    PluginFault,
    call::management::{ManagementRequest, ManagementResponse},
    client::{TypedCall, TypedReply},
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

const JSON: &str = "application/json";
type ApiError = (u16, String);
const MODELS: (&str, &str) = ("POST", "api/models");
const OPTIONS: (&str, &str) = ("GET", "api/options");
const HEALTH: (&str, &str) = ("GET", "api/health");
const CACHE: (&str, &str) = ("POST", "api/cache");
const PROBE: (&str, &str) = ("POST", "api/probe");

fn catalog_error(fault: PluginFault) -> ApiError {
    (502, format!("读取宿主目录失败：{}", fault.message))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ModelsRequest {
    client_key_id: String,
}

pub(crate) async fn handle(
    health: &Health,
    call: TypedCall<ManagementRequest>,
) -> Result<TypedReply<ManagementResponse>, PluginFault> {
    health.load(&call.host).await;
    let host = call.host.clone();
    let (status, body) = match route(health, call).await {
        Ok(body) => (200, body),
        Err((status, message)) => (status, json!({"error":message})),
    };
    // 测试请求不经过本插件的 observer，在这里存下来
    health.save(&host).await;
    Ok(TypedReply::new(ManagementResponse {
        status,
        content_type: JSON.into(),
        headers: vec![],
    })
    .with_payload(body.to_string().into_bytes()))
}

async fn route(health: &Health, call: TypedCall<ManagementRequest>) -> Result<Value, ApiError> {
    match (call.request.method.as_str(), call.request.path.as_str()) {
        PROBE => probe::run(&call.host, health, decode(&call)?).await,
        HEALTH => Ok(health.report()),
        CACHE => cache::read(&call.host, health.now(), decode(&call)?).await,
        OPTIONS => {
            if !call.payload.is_empty() {
                return Err((400, "此接口不接受请求正文".into()));
            }
            options::list(&call.host).await.map_err(catalog_error)
        }
        MODELS => {
            let request: ModelsRequest = decode(&call)?;
            if request.client_key_id.is_empty() {
                return Err((400, "请选择 Key".into()));
            }
            Ok(json!(
                host_calls::list_models(&call.host, request.client_key_id)
                    .await
                    .map_err(catalog_error)?
            ))
        }
        _ => Err((404, "未找到管理接口".into())),
    }
}

fn decode<T: DeserializeOwned>(call: &TypedCall<ManagementRequest>) -> Result<T, ApiError> {
    if !call
        .request
        .content_type
        .as_deref()
        .and_then(|value| value.split(';').next())
        .is_some_and(|mime| mime.trim().eq_ignore_ascii_case(JSON))
    {
        return Err((400, "请求正文需要 JSON 格式".into()));
    }
    // serde 的结构体也接受按字段顺序排列的数组，而管理接口只接受对象
    if !call.payload.trim_ascii_start().starts_with(b"{") {
        return Err((400, "请求正文需要 JSON 对象".into()));
    }
    serde_json::from_slice(&call.payload).map_err(|_| (400, "请求正文或字段有误".into()))
}
