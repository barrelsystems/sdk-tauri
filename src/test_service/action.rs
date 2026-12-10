//! Native actions driven by the standalone conformance service.

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
/// Native action being prepared or exercised.
pub enum Stage {
    /// Prepare or download the available artifact.
    PreDownload,
    /// Prepare or apply the verified download.
    PreApply,
}
