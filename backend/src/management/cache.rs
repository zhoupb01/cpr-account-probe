//! 从宿主用量统计里读每个账号各模型的输入和缓存 Token

use super::ApiError;
use gateway_plugin_sdk::{
    PluginFault,
    call::services::usage::{
        QueryUsageStatistics, UsageGrouping, UsageMetric, UsageReadFilter, UsageReadItem,
        UsageRecordFilter,
    },
    client::HostClient,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CacheRequest {
    account_ids: Vec<String>,
    days: u8,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ModelUsage {
    model: String,
    requests: u64,
    input_tokens: u64,
    cached_input_tokens: u64,
}

pub(super) async fn read(
    host: &HostClient,
    now: u64,
    request: CacheRequest,
) -> Result<Value, ApiError> {
    let end_ms = now as i64;
    let start_ms = end_ms - i64::from(request.days) * DAY_MS;
    let mut accounts = BTreeMap::new();
    // 宿主的统计不能按账号分组，只能逐个查；依次查是为了少占宿主的统计连接
    for id in request.account_ids {
        let models = account(host, &id, start_ms, end_ms)
            .await
            .map_err(|fault| (502, format!("读取用量失败：{}", fault.message)))?;
        accounts.insert(id, models);
    }
    Ok(json!({"accounts":accounts}))
}

async fn account(
    host: &HostClient,
    id: &str,
    start_ms: i64,
    end_ms: i64,
) -> Result<Vec<ModelUsage>, PluginFault> {
    let mut reader = host
        .query_usage_statistics(QueryUsageStatistics {
            filter: UsageReadFilter {
                records: UsageRecordFilter {
                    start_ms,
                    end_ms,
                    provider: None,
                    model: None,
                    account_ref: Some(id.into()),
                    client_key_ref: None,
                },
                routing_group_ref: None,
            },
            group_by: UsageGrouping::Model,
            batch_size: None,
        })
        .await?;
    let mut models = Vec::new();
    while let Some(batch) = reader.next_batch().await? {
        for item in batch.items {
            let UsageReadItem::Statistics(row) = item else {
                continue;
            };
            // 总计行、没记下模型的请求和没上报缓存的模型都算不出命中率
            let values = row.metrics.values;
            if let Some(model) = row.group.and_then(|group| group.model)
                && let Some(input) = values.get(&UsageMetric::InputTokens)
                && let Some(cached) = values.get(&UsageMetric::CachedInputTokens)
            {
                models.push(ModelUsage {
                    model,
                    requests: values[&UsageMetric::CompletedRequestCount].get(),
                    input_tokens: input.get(),
                    cached_input_tokens: cached.get(),
                });
            }
        }
    }
    models.sort_by_key(|usage| std::cmp::Reverse(usage.input_tokens));
    Ok(models)
}
