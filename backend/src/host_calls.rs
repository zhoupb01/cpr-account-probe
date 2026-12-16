//! 用 SDK 合同收发模型目录与执行回调

use gateway_plugin_sdk::{
    ErrorCode, PluginFault,
    call::host::{
        self, ModelEventBatch, ModelExecuteRequest, ModelListRequest, ModelListResult,
        ModelStreamCloseRequest, ModelStreamReadRequest, ModelStreamReadResult, ModelStreamResult,
    },
    client::{HostClient, SessionError},
};
use serde::{Serialize, de::DeserializeOwned};

pub(crate) const PROTOCOL: &str = "openai";

pub(crate) async fn list_models(
    host: &HostClient,
    key: String,
) -> Result<ModelListResult, PluginFault> {
    let request = ModelListRequest {
        client_key_id: key,
        protocol: PROTOCOL.into(),
        client_version: concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION")).into(),
    };
    callback(host, host::MODELS_LIST, request, vec![])
        .await
        .map(|(result, _)| result)
}

pub(crate) async fn execute(
    host: &HostClient,
    request: ModelExecuteRequest,
    body: Vec<u8>,
) -> Result<ModelStreamResult, PluginFault> {
    callback(host, host::MODEL_EXECUTE_STREAM, request, body)
        .await
        .map(|(result, _)| result)
}

pub(crate) async fn read(
    host: &HostClient,
    stream: &str,
) -> Result<(ModelEventBatch, bool), PluginFault> {
    // 读取窗口与宿主默认的模型流缓冲上限一致
    let request = ModelStreamReadRequest {
        stream: stream.into(),
        maximum_bytes: 1024 * 1024,
    };
    let (result, payload): (ModelStreamReadResult, _) =
        callback(host, host::MODEL_STREAM_READ, request, vec![]).await?;
    let batch = if result.end && payload.is_empty() {
        ModelEventBatch::default()
    } else {
        ModelEventBatch::decode(&payload)
            .map_err(|_| PluginFault::new(ErrorCode::Fault, "模型事件格式有误"))?
    };
    Ok((batch, result.end))
}

pub(crate) async fn close(host: &HostClient, stream: String) -> Result<(), PluginFault> {
    let request = ModelStreamCloseRequest { stream };
    callback::<serde_json::Value>(host, host::MODEL_STREAM_CLOSE, request, vec![])
        .await
        .map(|_| ())
}

pub(crate) async fn callback<T: DeserializeOwned>(
    host: &HostClient,
    method: &str,
    params: impl Serialize,
    payload: Vec<u8>,
) -> Result<(T, Vec<u8>), PluginFault> {
    let invalid = |_| PluginFault::new(ErrorCode::Fault, "宿主回调格式有误");
    let reply = host
        .call(
            method,
            serde_json::to_value(params).map_err(invalid)?,
            payload,
        )
        .await
        .map_err(SessionError::into_plugin_fault)?;
    Ok((
        serde_json::from_value(reply.result).map_err(invalid)?,
        reply.payload,
    ))
}
