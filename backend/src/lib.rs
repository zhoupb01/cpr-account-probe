//! 从同一份作者清单组装监听和管理接口

mod health;
mod host_calls;
mod listener;
mod management;
mod marker;
mod store;

use gateway_plugin_sdk::{
    Manifest, ManifestError,
    client::{AuthorError, ComposedPlugin, PluginBuilder, methods},
};
use std::sync::Arc;

pub fn manifest() -> Result<Manifest, ManifestError> {
    Manifest::from_author_slice(include_bytes!("../../plugin.json"))
}

pub fn plugin(manifest: Manifest, now: fn() -> u64) -> Result<ComposedPlugin, AuthorError> {
    let registration = management::registration(&manifest);
    let listener = Arc::new(listener::Listener::new(now));
    let observer = Arc::clone(&listener);
    let requests = Arc::clone(&listener);
    PluginBuilder::from_manifest(manifest)?
        .middleware(move |call| Arc::clone(&requests).middleware(call))?
        .on(methods::OBSERVE, move |call| {
            Arc::clone(&observer).observe(call)
        })?
        .management(registration, move |call| {
            let listener = Arc::clone(&listener);
            async move { management::handle(&listener.health, call).await }
        })?
        .build()
}
