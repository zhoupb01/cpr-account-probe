//! 从同一份作者清单组装管理插件

mod host_calls;
mod management;

use gateway_plugin_sdk::{
    Manifest, ManifestError,
    client::{AuthorError, ComposedPlugin, PluginBuilder},
};

pub fn manifest() -> Result<Manifest, ManifestError> {
    Manifest::from_author_slice(include_bytes!("../../plugin.json"))
}

pub fn plugin(manifest: Manifest) -> Result<ComposedPlugin, AuthorError> {
    let registration = management::registration(&manifest);
    PluginBuilder::from_manifest(manifest)?
        .management(registration, management::handle)?
        .build()
}
