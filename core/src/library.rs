//! Installation inventory and provider release selection.
use serde_json::{json, Value};

pub fn catalog() -> Value {
    json!({"inference_providers":{},"sandbox_providers":[]})
}

/// Resolve the organization's chosen implementation, never a different
/// organization's latest installation. Legacy registrations reconcile on CLI add.
pub async fn installed_provider<'e, E: sqlx::Executor<'e, Database = sqlx::Postgres>>(
    executor: E,
    registry: &magicmtn_provider_framework::host::Registry,
    provider: &str,
    organization: Option<uuid::Uuid>,
) -> anyhow::Result<magicmtn_provider_framework::host::Installed> {
    let Some(org) = organization else {
        return registry.active(provider);
    };
    let version: Option<String> = sqlx::query_scalar("SELECT version FROM organization_providers WHERE organization_id=$1 AND provider=$2 AND status='enabled'")
        .bind(org).bind(provider).fetch_optional(executor).await?;
    let version =
        version.ok_or_else(|| anyhow::anyhow!("provider outside organization Registry"))?;
    anyhow::ensure!(
        !version.is_empty(),
        "re-add legacy provider through the CLI to select its installed version"
    );
    registry.installed(provider, &version)
}
