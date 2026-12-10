use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::Runtime;

use crate::updates::adapters::Adapter;
use crate::updates::models::state::UpdateState;
use crate::updates::persistence::buffered_facts::BufferedFactsStore;
use crate::updates::persistence::version_expectation::VersionExpectationStore;
use crate::updates::ActionError;

/// Native action callbacks shared with the cadence runtime
/// rather than threaded through as separate positional arguments.
pub struct ActionContext<'a> {
    /// Awaited inline before `Applying`'s real native install call --
    /// the one check-in that must land before the process can disappear.
    pub sync_before_apply: Pin<Box<dyn Future<Output = ()> + Send + Sync + 'a>>,
}

/// Serializes native update actions and records applying before installer handoff.
pub struct HostControl {
    pending_install: AtomicBool,
    action_in_progress: AtomicBool,
    action_idle: tokio::sync::Notify,
}

impl HostControl {
    pub fn new() -> Self {
        Self {
            pending_install: AtomicBool::new(false),
            action_in_progress: AtomicBool::new(false),
            action_idle: tokio::sync::Notify::new(),
        }
    }

    pub(crate) async fn wait_until_idle(&self) {
        loop {
            let notified = self.action_idle.notified();

            tokio::pin!(notified);
            notified.as_mut().enable();

            if !self.action_in_progress.load(Ordering::SeqCst) {
                return;
            }

            notified.await;
        }
    }

    pub fn has_pending_install(&self) -> bool {
        self.pending_install.load(Ordering::SeqCst)
    }

    /// For the quit-deferral path only, once it's decided to finish exiting
    /// without installing -- lets the re-triggered `ExitRequested` pass
    /// straight through instead of deferring on this same pending install.
    pub fn clear_pending_install(&self) {
        self.pending_install.store(false, Ordering::SeqCst);
    }

    /// Call after `Adapter::check_for_updates` -- downloads only if the
    /// adapter landed on `Available` and the host has `auto_download` on.
    pub async fn maybe_download<R: Runtime>(
        &self,
        ctx: &ActionContext<'_>,
        adapter: &Adapter,
        facts: &BufferedFactsStore<R>,
        auto_download: bool,
    ) {
        if auto_download {
            let _ = self.download_update(ctx, adapter, facts).await;
        }
    }

    /// A download requires a native update to be available.
    pub async fn download_update<R: Runtime>(
        &self,
        _ctx: &ActionContext<'_>,
        adapter: &Adapter,
        facts: &BufferedFactsStore<R>,
    ) -> Result<(), ActionError> {
        let _reservation = reserve_action(self)?;

        if !matches!(adapter.state(), UpdateState::Available { .. }) {
            return Err(ActionError::NoUpdateAvailable);
        }

        adapter.download_update(facts).await;

        if adapter.state() == UpdateState::Downloaded {
            self.pending_install.store(true, Ordering::SeqCst);
        }

        match adapter.state() {
            UpdateState::Downloaded => Ok(()),
            UpdateState::UpdateCancelled => Err(ActionError::Cancelled),
            _ => Err(ActionError::Failed(adapter.last_error())),
        }
    }

    /// Authorize a verified download immediately before apply and await the bounded applying
    /// report before native handoff.
    #[allow(clippy::too_many_arguments)]
    pub async fn apply_update<R: Runtime>(
        &self,
        ctx: ActionContext<'_>,
        adapter: &Adapter,
        facts: &BufferedFactsStore<R>,
        version_expectations: &VersionExpectationStore<R>,
        version_expectation_path: &Path,
    ) -> Result<(), ActionError> {
        let _reservation = reserve_action(self)?;

        if adapter.state() != UpdateState::Downloaded {
            return Err(ActionError::NothingDownloadedYet);
        }

        // Awaited, not fire-and-forget: a successful Windows install
        // can exit the process immediately once `quit_and_install`
        // returns, so this must land on disk before that call starts.
        if let Some(version) = adapter.target_version().await {
            version_expectations
                .set(version_expectation_path, &version)
                .await;
        }

        self.pending_install.store(false, Ordering::SeqCst);
        adapter.quit_and_install(facts, ctx.sync_before_apply).await;

        // The classified failure already explains this apply attempt;
        // clear its marker to prevent a duplicate report on next launch.
        if matches!(adapter.state(), UpdateState::Failed { .. }) {
            self.pending_install.store(false, Ordering::SeqCst);
            version_expectations.clear(version_expectation_path).await;
            return Err(ActionError::Failed(adapter.last_error()));
        }

        Ok(())
    }
}

struct ActionReservation<'a>(&'a HostControl);

impl Drop for ActionReservation<'_> {
    fn drop(&mut self) {
        self.0.action_in_progress.store(false, Ordering::SeqCst);
        self.0.action_idle.notify_waiters();
    }
}

fn reserve_action(host: &HostControl) -> Result<ActionReservation<'_>, ActionError> {
    host.action_in_progress
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .map(|_| ActionReservation(host))
        .map_err(|_| ActionError::AlreadyInProgress)
}

impl Default for HostControl {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::updates::persistence::buffered_facts::BufferedFactsStore;
    use crate::updates::persistence::test_support::mock_app;

    // An unreachable address, never actually dialed: every test here exercises
    // only the guard clause that returns before any real adapter/network work.
    fn unreachable_ctx() -> ActionContext<'static> {
        ActionContext {
            // Every test below hits a guard clause before this is ever
            // polled -- a real future is only needed past that point.
            sync_before_apply: Box::pin(async {}),
        }
    }

    #[tokio::test]
    async fn download_update_is_a_no_op_when_the_adapter_is_not_available() {
        let host_control = HostControl::new();
        let adapter = Adapter::new();
        let app = mock_app();
        let facts = BufferedFactsStore::new(app.handle().clone());

        assert_eq!(
            host_control
                .download_update(&unreachable_ctx(), &adapter, &facts)
                .await,
            Err(ActionError::NoUpdateAvailable)
        );

        assert_eq!(adapter.state(), UpdateState::Idle);
        assert!(!host_control.has_pending_install());
    }

    #[tokio::test]
    async fn apply_update_is_a_no_op_when_nothing_has_downloaded() {
        let host_control = HostControl::new();
        let adapter = Adapter::new();
        let app = mock_app();
        let facts = BufferedFactsStore::new(app.handle().clone());
        let version_expectations = VersionExpectationStore::new(app.handle().clone());
        let version_expectation_path = std::env::temp_dir().join("unused-version-expectation.json");

        let applied = host_control
            .apply_update(
                unreachable_ctx(),
                &adapter,
                &facts,
                &version_expectations,
                &version_expectation_path,
            )
            .await;

        // No panic, no state change, and a reported non-apply is the whole
        // assertion -- there's nothing yet to apply, so this must stay a
        // quiet no-op the caller can also tell wasn't a real apply.
        assert!(applied.is_err());
        assert_eq!(adapter.state(), UpdateState::Idle);
    }

    #[tokio::test]
    async fn maybe_download_does_nothing_when_auto_download_is_off() {
        let host_control = HostControl::new();
        let adapter = Adapter::new();
        let app = mock_app();
        let facts = BufferedFactsStore::new(app.handle().clone());

        host_control
            .maybe_download(&unreachable_ctx(), &adapter, &facts, false)
            .await;

        assert_eq!(adapter.state(), UpdateState::Idle);
    }
}
