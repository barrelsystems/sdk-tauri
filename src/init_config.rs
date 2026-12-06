/// Shared SDK connection settings and update behavior.
#[derive(Debug, Clone, Default)]
pub struct InitConfig {
    /// Non-secret value identifying which Barrel project this install's
    /// check-ins belong to. Safe to embed in a distributed binary.
    pub project_token: String,
    /// Advanced reporting endpoint override. Omit to use Barrel Cloud.
    pub base_url: Option<String>,
    /// Enable diagnostic logging.
    pub debug: bool,
    /// Update-specific settings.
    pub updates: crate::updates::Config,
}
