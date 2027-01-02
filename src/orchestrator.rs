// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Orchestrates the full speed test lifecycle.
//!
//! Delegates phase execution to the [`phases`](crate::phases) module,
//! which provides OCP via function-based phase definitions.

use crate::config::{Config, ConfigProvider};

use crate::phase_runner::{DefaultPhaseRunner, PhaseRunner};
use crate::result_processor::{DefaultResultProcessor, ResultProcessor};

use crate::error::Error;
use crate::http;
// HttpClient and ReqwestClient are injected via DI; no direct import needed
use crate::profiles::UserProfile;
use crate::storage::{LoadHistory, SaveResult};
use crate::task_runner::TestRunResult;
use crate::terminal;
use crate::types::TestResult;

/// Early-exit flags extracted from Args — these control flow, not configuration.
#[derive(Clone)]
pub(crate) struct EarlyExitFlags {
    pub(crate) generate_completion: Option<crate::cli::ShellType>,
    pub(crate) dry_run: bool,
    pub(crate) no_live_ui: bool,
}

impl EarlyExitFlags {
    pub(crate) fn from_args(args: &crate::cli::Args) -> Self {
        Self {
            generate_completion: args.generate_completion,
            dry_run: args.dry_run,
            no_live_ui: args.no_live_ui,
        }
    }
}

/// Builder for storage components - enables dependency injection.
pub struct StorageBuilder {
    saver: Option<std::sync::Arc<dyn SaveResult + Send + Sync>>,
    history: Option<std::sync::Arc<dyn LoadHistory + Send + Sync>>,
}

impl StorageBuilder {
    pub fn new() -> Self {
        Self {
            saver: None,
            history: None,
        }
    }

    pub fn with_saver(mut self, saver: impl SaveResult + 'static) -> Self {
        self.saver = Some(std::sync::Arc::new(saver));
        self
    }

    pub fn with_saver_arc(mut self, saver: std::sync::Arc<dyn SaveResult + Send + Sync>) -> Self {
        self.saver = Some(saver);
        self
    }

    pub fn with_history(mut self, history: impl LoadHistory + 'static) -> Self {
        self.history = Some(std::sync::Arc::new(history));
        self
    }

    pub fn with_history_arc(
        mut self,
        history: std::sync::Arc<dyn LoadHistory + Send + Sync>,
    ) -> Self {
        self.history = Some(history);
        self
    }

    /// Build storage components, defaulting to FileStorage if not provided.
    fn build(
        self,
    ) -> (
        std::sync::Arc<dyn SaveResult + Send + Sync>,
        std::sync::Arc<dyn LoadHistory + Send + Sync>,
    ) {
        let saver = self.saver.unwrap_or_else(|| {
            std::sync::Arc::new(crate::storage::FileStorage::new())
                as std::sync::Arc<dyn SaveResult + Send + Sync>
        });
        let history = self.history.unwrap_or_else(|| {
            std::sync::Arc::new(crate::storage::FileStorage::new())
                as std::sync::Arc<dyn LoadHistory + Send + Sync>
        });
        (saver, history)
    }
}

impl Default for StorageBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Orchestrates the full speed test lifecycle.
///
/// A thin wrapper that holds configuration/resources and delegates
/// phase execution to the phases module.
pub struct Orchestrator {
    pub(crate) config: std::sync::Arc<dyn ConfigProvider>,
    pub(crate) client: reqwest::Client,

    early_exit: EarlyExitFlags,
    saver: std::sync::Arc<dyn SaveResult + Send + Sync>,
    history: std::sync::Arc<dyn LoadHistory + Send + Sync>,
    processor: std::sync::Arc<dyn ResultProcessor + Send + Sync>,

    phase_runner: std::sync::Arc<dyn PhaseRunner + Send + Sync>,
    services: std::sync::Arc<dyn crate::services::Services>,
    library_api: bool,
    last_result: std::sync::Mutex<Option<TestResult>>,
}

impl Orchestrator {
    // Internal shortcut to the underlying Config
    fn cfg(&self) -> &Config {
        self.config.config()
    }

    /// Create a new orchestrator from a configuration that [`crate::config::resolve()`]
    /// accepted for `args`.
    pub fn from_resolved(args: &crate::cli::Args, config: Config) -> Result<Self, Error> {
        Self::from_config_with_mode(config, EarlyExitFlags::from_args(args), false)
    }

    /// Library runs read no config file and print nothing.
    pub(crate) fn new_for_library(args: crate::cli::Args) -> Result<Self, Error> {
        let resolved = crate::config::resolve(&args, &crate::config::ConfigFile::Ignored)
            .map_err(|rejected| rejected.error)?;
        Self::from_config_with_mode(resolved.config, EarlyExitFlags::from_args(&args), true)
    }

    /// Create an orchestrator from pre-built config.
    #[cfg(test)]
    pub(crate) fn from_config(config: Config, early_exit: EarlyExitFlags) -> Result<Self, Error> {
        Self::from_config_with_mode(config, early_exit, false)
    }

    fn from_config_with_mode(
        config: Config,
        early_exit: EarlyExitFlags,
        library_api: bool,
    ) -> Result<Self, Error> {
        Self::from_config_with_storage_and_mode(
            config,
            early_exit,
            StorageBuilder::new(),
            library_api,
        )
    }

    /// Create an orchestrator from pre-built config with custom storage.
    #[cfg(test)]
    pub(crate) fn from_config_with_storage(
        config: Config,
        early_exit: EarlyExitFlags,
        storage: StorageBuilder,
    ) -> Result<Self, Error> {
        Self::from_config_with_storage_and_mode(config, early_exit, storage, false)
    }

    fn from_config_with_storage_and_mode(
        config: Config,
        early_exit: EarlyExitFlags,
        storage: StorageBuilder,
        library_api: bool,
    ) -> Result<Self, Error> {
        // Fail before a long measurement if `--share` cannot work.
        crate::share::preflight(config.share())?;

        let http_settings = http::Settings::from(&config);
        let client = http::create_client(&http_settings)?;

        let (saver, history) = storage.build();
        let services = std::sync::Arc::new(crate::services::ServiceContainer::new(client.clone()));

        Ok(Self {
            config: std::sync::Arc::new(config),
            client,

            early_exit,
            saver,
            history,
            processor: std::sync::Arc::new(DefaultResultProcessor),
            phase_runner: std::sync::Arc::new(DefaultPhaseRunner::new()),
            services,
            library_api,
            last_result: std::sync::Mutex::new(None),
        })
    }

    /// Access the service container.
    #[must_use]
    pub fn services(&self) -> &dyn crate::services::Services {
        self.services.as_ref()
    }

    /// Clone the services Arc for creating PhaseContext.
    pub fn services_arc(&self) -> std::sync::Arc<dyn crate::services::Services> {
        self.services.clone()
    }

    /// Replace discovery services, for embedded use or local integration tests.
    pub fn with_services(mut self, services: impl crate::services::Services + 'static) -> Self {
        self.services = std::sync::Arc::new(services);
        self
    }

    /// Run the full speed test workflow.
    pub async fn run(&self) -> Result<(), Error> {
        self.phase_runner.run_all(self).await
    }

    pub(crate) async fn run_for_library(&self) -> Result<TestResult, Error> {
        self.phase_runner.run_all(self).await?;
        self.last_result
            .lock()
            .map_err(|e| Error::context(format!("result lock poisoned: {e}")))?
            .take()
            .ok_or_else(|| Error::context("speed test completed without producing a result"))
    }

    pub(crate) fn record_result(&self, result: TestResult) -> Result<(), Error> {
        let mut last_result = self
            .last_result
            .lock()
            .map_err(|e| Error::context(format!("result lock poisoned: {e}")))?;
        *last_result = Some(result);
        Ok(())
    }

    pub(crate) fn is_library_api(&self) -> bool {
        self.library_api
    }

    /// Whether verbose output should be shown.
    #[must_use]
    pub fn is_verbose(&self) -> bool {
        if self.library_api || self.cfg().quiet() {
            return false;
        }
        let format_non_verbose = self.cfg().format().is_some_and(|f| f.is_non_verbose());
        !self.cfg().simple()
            && !self.cfg().json()
            && !self.cfg().csv()
            && !self.cfg().list()
            && !format_non_verbose
    }

    /// Whether terminal progress can be rendered safely on stderr.
    #[must_use]
    pub fn is_progress_enabled(&self) -> bool {
        use std::io::IsTerminal;
        let machine_format = self.cfg().format().map_or_else(
            || self.cfg().json() || self.cfg().csv(),
            crate::config::Format::is_machine_readable,
        );
        !self.library_api
            && !self.cfg().quiet()
            && !self.cfg().minimal()
            && !self.early_exit.no_live_ui
            && !crate::terminal::no_animation()
            && std::env::var_os("CI").is_none()
            && !machine_format
            && self.cfg().format() != Some(crate::config::Format::Minimal)
            && !self.cfg().list()
            && crate::terminal::supports_live_updates(std::io::stderr().is_terminal())
    }

    /// Check if this is a simple/quiet mode.
    #[must_use]
    pub fn is_simple_mode(&self) -> bool {
        self.cfg().simple()
            || self.cfg().quiet()
            || self.cfg().format() == Some(crate::config::Format::Simple)
    }

    /// Access the configuration (read-only).
    #[must_use]
    pub fn config(&self) -> &Config {
        self.cfg()
    }

    /// Access early-exit flags.
    #[must_use]
    pub(crate) fn early_exit(&self) -> &EarlyExitFlags {
        &self.early_exit
    }

    /// Access result saver (for persisting a result).
    #[must_use]
    pub fn saver(&self) -> &dyn SaveResult {
        self.saver.as_ref()
    }

    /// Access history provider (optional).
    #[must_use]
    pub fn history(&self) -> &dyn LoadHistory {
        self.history.as_ref()
    }

    /// Access the HTTP client for async operations.
    pub fn http_client(&self) -> &reqwest::Client {
        &self.client
    }

    /// Output results after test completion.
    pub(crate) fn output_results(
        &self,
        result: &mut TestResult,
        dl_result: &TestRunResult,
        ul_result: &TestRunResult,
        elapsed: std::time::Duration,
    ) -> Result<(), Error> {
        let profile = self
            .cfg()
            .profile()
            .and_then(UserProfile::from_name)
            .unwrap_or_default();
        // Grade results via injected processor (OCP)
        self.processor.process(result, profile);

        let output_format = crate::output_strategy::resolve_output_format(
            self.cfg(),
            dl_result,
            ul_result,
            elapsed,
        );

        if !self.library_api {
            let format = self.cfg().format();
            use crate::formatter::OutputFormat;
            // The card report states degradation and the profile itself.
            let cards = matches!(output_format, OutputFormat::Dashboard { .. });
            if !cards
                && !matches!(
                    output_format,
                    OutputFormat::Json
                        | OutputFormat::Jsonl
                        | OutputFormat::Detailed { minimal: true, .. }
                )
            {
                for (label, phase) in [
                    ("Download", &result.phases.download),
                    ("Upload", &result.phases.upload),
                ] {
                    if phase.state != crate::types::PhaseState::Completed {
                        continue;
                    }
                    if let Some(reason) = &phase.reason {
                        eprintln!(
                            "{label} degraded: {}",
                            terminal::sanitize_display_text(reason, 120)
                        );
                    }
                }
            }
            if !cards
                && !matches!(
                    output_format,
                    OutputFormat::Json | OutputFormat::Jsonl | OutputFormat::Csv { .. }
                )
            {
                eprintln!("Profile: {}", profile.name());
            }
            if format == Some(crate::config::Format::Minimal) {
                crate::formatter::format_minimal_for_profile(
                    result,
                    self.cfg().bytes(),
                    profile,
                    self.cfg().theme(),
                )?;
            } else {
                // The run is saved after this, so the history holds only earlier runs.
                let comparison = cards.then(|| self.recent_comparison(result)).flatten();
                output_format.format_with_history(
                    result,
                    self.cfg().bytes(),
                    comparison.as_ref(),
                )?;
            }
        }
        Ok(())
    }

    fn recent_comparison(&self, result: &TestResult) -> Option<crate::history::Comparison> {
        match self.history.load_recent(usize::MAX) {
            Ok(earlier) => crate::history::compare_with_recent(result, &earlier),
            Err(e) => {
                eprintln!("Warning: Failed to load history for the comparison: {e}");
                None
            }
        }
    }

    fn print_kv(nc: bool, key: &str, value: &str) {
        if nc {
            eprintln!("  {key}: {value}");
        } else {
            use owo_colors::OwoColorize;
            eprintln!("  {}: {}", key.dimmed(), value.cyan());
        }
    }

    /// Validate configuration and print confirmation without running tests.
    pub(crate) fn run_dry_run(&self) {
        let nc = terminal::no_color();
        let config = self.config();

        if nc {
            eprintln!("Configuration valid:");
        } else {
            use owo_colors::OwoColorize;
            eprintln!("{}", "Configuration valid:".green().bold());
        }

        Self::print_kv(nc, "Timeout", &format!("{}s", config.timeout()));
        Self::print_kv(nc, "Format", self.format_description());
        if config.quiet() {
            Self::print_kv(nc, "Quiet", "enabled");
        }
        if let Some(source) = config.source() {
            Self::print_kv(nc, "Source IP", source);
        }
        if config.no_download() {
            Self::print_kv(nc, "Download test", "disabled");
        }
        if config.no_upload() {
            Self::print_kv(nc, "Upload test", "disabled");
        }
        if config.single() {
            Self::print_kv(nc, "Streams", "single");
        }
        if config.ca_cert().is_some() {
            Self::print_kv(nc, "CA cert", "custom certificate configured");
        }
        if let Some(tls_version) = config.tls_version() {
            Self::print_kv(nc, "TLS version", tls_version);
        }
        if config.pin_certs() {
            Self::print_kv(nc, "TLS domain restriction", "speedtest.net/ookla.com");
        }

        if nc {
            eprintln!("\nDry run complete. Run without --dry-run to perform speed test.");
        } else {
            use owo_colors::OwoColorize;
            eprintln!(
                "\n{}",
                "Dry run complete. Run without --dry-run to perform speed test.".bright_black()
            );
        }
    }

    /// Return a human-readable description of the output format.
    fn format_description(&self) -> &'static str {
        match self.cfg().format() {
            Some(f) => f.label(),
            None if self.cfg().minimal() => "Detailed (default)",
            None => "Dashboard (default)",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::OutputConfig;

    struct ResultPhaseRunner;

    #[async_trait::async_trait]
    impl PhaseRunner for ResultPhaseRunner {
        async fn run_all(&self, orch: &Orchestrator) -> Result<(), Error> {
            let mut result = crate::types::TestResult::default();
            result.server.name = "captured server".into();
            orch.record_result(result)
        }
    }

    struct FailingPhaseRunner;

    #[async_trait::async_trait]
    impl PhaseRunner for FailingPhaseRunner {
        async fn run_all(&self, _orch: &Orchestrator) -> Result<(), Error> {
            Err(Error::context("measurement failed"))
        }
    }

    #[tokio::test]
    async fn library_run_returns_report_and_disables_verbose_mode() {
        let mut orch = Orchestrator::new_for_library(crate::cli::Args::default()).unwrap();
        orch.phase_runner = std::sync::Arc::new(ResultPhaseRunner);

        assert!(orch.is_library_api());
        assert!(!orch.is_verbose());
        let report = orch.run_for_library().await.unwrap();
        assert_eq!(report.server.name, "captured server");
    }

    /// Printing cannot be observed from inside the process, so the test runs itself as a child.
    ///
    /// The mock server stays in the parent. The timed upload drops requests that are still being
    /// sent, and `wiremock` can panic on those; in the child, that message would look like
    /// something the library printed (#353).
    #[tokio::test]
    #[ignore = "requires local socket binding"]
    async fn socket_regression_library_run_falls_back_to_http_silently() {
        const SERVER_URL: &str = "NETSPEED_LIBRARY_FALLBACK_SERVER_URL";
        if let Ok(server_url) = std::env::var(SERVER_URL) {
            let args = crate::cli::Args {
                server_url: Some(server_url),
                protocol: Some(crate::cli::TransportType::Auto),
                duration: Some(std::time::Duration::from_secs(1)),
                quiet: Some(true),
                ..crate::cli::Args::default()
            };
            let report = Orchestrator::new_for_library(args)
                .unwrap()
                .run_for_library()
                .await
                .unwrap();
            assert_eq!(report.transport, "http");
            assert!(report.download.is_some() && report.upload.is_some());
            return;
        }

        let mock = wiremock::MockServer::start().await;
        wiremock::Mock::given(wiremock::matchers::method("POST"))
            .respond_with(wiremock::ResponseTemplate::new(200).set_body_string("OK"))
            .mount(&mock)
            .await;
        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .respond_with(
                wiremock::ResponseTemplate::new(200)
                    .set_body_bytes(vec![0; 256 * 1024])
                    .set_delay(std::time::Duration::from_millis(25)),
            )
            .mount(&mock)
            .await;

        // The mock server has its own thread, so waiting here does not block it.
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "orchestrator::tests::socket_regression_library_run_falls_back_to_http_silently",
                "--ignored",
                "--nocapture",
            ])
            .env(SERVER_URL, mock.uri())
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{stdout}{stderr}");
        assert!(
            stdout.contains("1 passed"),
            "the child ran no test: {stdout}"
        );
        assert!(!stdout.contains("Warning"), "{stdout}");
        assert_eq!(stderr, "");
    }

    #[tokio::test]
    async fn library_run_propagates_measurement_errors() {
        let mut orch = Orchestrator::new_for_library(crate::cli::Args::default()).unwrap();
        orch.phase_runner = std::sync::Arc::new(FailingPhaseRunner);

        let error = orch.run_for_library().await.unwrap_err();
        assert!(error.to_string().contains("measurement failed"));
    }

    #[tokio::test]
    async fn library_result_phase_does_not_save_history() {
        struct CountingSaver(std::sync::atomic::AtomicUsize);

        impl crate::storage::SaveResult for CountingSaver {
            fn save(&self, _result: &crate::types::TestResult) -> Result<(), Error> {
                self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            }
        }

        let mut orch = Orchestrator::new_for_library(crate::cli::Args::default()).unwrap();
        let saver = std::sync::Arc::new(CountingSaver(std::sync::atomic::AtomicUsize::new(0)));
        orch.saver = saver.clone();
        let mut context = crate::phases::PhaseContext::new(orch.services_arc()).with_server(
            crate::types::Server {
                id: "test".into(),
                url: "http://127.0.0.1/upload.php".into(),
                name: "test server".into(),
                sponsor: "test sponsor".into(),
                country: "CA".into(),
                lat: 0.0,
                lon: 0.0,
                distance: 0.0,
            },
        );

        assert!(matches!(
            crate::phases::run_result(&orch, &mut context).await,
            crate::phases::PhaseOutcome::PhaseCompleted
        ));
        assert_eq!(saver.0.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert!(!orch.is_verbose());
        let report = orch.last_result.lock().unwrap().take().unwrap();
        assert_eq!(report.server.name, "test server");
    }

    fn orch_from_config(config: Config, early_exit: EarlyExitFlags) -> Orchestrator {
        Orchestrator::from_config(config, early_exit).unwrap()
    }

    fn default_early_exit() -> EarlyExitFlags {
        EarlyExitFlags {
            generate_completion: None,
            dry_run: false,
            no_live_ui: false,
        }
    }

    #[test]
    fn test_orchestrator_creation() {
        let orch = Orchestrator::from_config(Config::default(), default_early_exit());
        assert!(orch.is_ok());
    }

    #[test]
    fn test_is_verbose_default() {
        let orch = orch_from_config(Config::default(), default_early_exit());
        assert!(orch.is_verbose());
    }

    #[test]
    fn test_is_verbose_quiet() {
        let config = Config {
            output: OutputConfig {
                quiet: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let orch = orch_from_config(config, default_early_exit());
        assert!(!orch.is_verbose());
    }

    #[test]
    fn live_progress_respects_explicit_disable_and_machine_formats() {
        let mut flags = default_early_exit();
        flags.no_live_ui = true;
        let orch = Orchestrator::from_config(Config::default(), flags).unwrap();
        assert!(!orch.is_progress_enabled());

        let config = Config {
            output: OutputConfig {
                format: Some(crate::config::Format::Json),
                ..Default::default()
            },
            ..Default::default()
        };
        let orch = orch_from_config(config, default_early_exit());
        assert!(!orch.is_progress_enabled());

        let config = Config {
            output: OutputConfig {
                minimal: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let orch = orch_from_config(config, default_early_exit());
        assert!(!orch.is_progress_enabled());
    }

    #[test]
    fn test_is_simple_mode_default() {
        let orch = orch_from_config(Config::default(), default_early_exit());
        assert!(!orch.is_simple_mode());
    }

    #[test]
    fn test_is_simple_mode_simple() {
        let config = Config {
            output: OutputConfig {
                simple: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let orch = orch_from_config(config, default_early_exit());
        assert!(orch.is_simple_mode());
    }

    #[test]
    fn test_dry_run_succeeds() {
        let early_exit = EarlyExitFlags {
            dry_run: true,
            ..default_early_exit()
        };
        let orch = orch_from_config(Config::default(), early_exit);
        orch.run_dry_run();
    }

    #[test]
    fn test_early_exit_flags_default() {
        let flags = default_early_exit();
        assert!(flags.generate_completion.is_none());
        assert!(!flags.dry_run);
    }

    #[test]
    fn test_storage_builder_defaults() {
        let shared = std::sync::Arc::new(crate::storage::MockStorage::new());
        let saver = shared.clone() as std::sync::Arc<dyn crate::storage::SaveResult + Send + Sync>;
        let history =
            shared.clone() as std::sync::Arc<dyn crate::storage::LoadHistory + Send + Sync>;

        let builder = StorageBuilder::new()
            .with_saver_arc(saver)
            .with_history_arc(history);
        let (saver, history) = builder.build();
        <dyn crate::storage::SaveResult>::save(&*saver, &crate::types::TestResult::default())
            .unwrap();
        let _ = <dyn crate::storage::LoadHistory>::load_recent(&*history, 1);
    }

    #[test]
    fn test_storage_builder_custom() {
        let shared = std::sync::Arc::new(crate::storage::MockStorage::new());
        let saver = shared.clone() as std::sync::Arc<dyn crate::storage::SaveResult + Send + Sync>;
        let history =
            shared.clone() as std::sync::Arc<dyn crate::storage::LoadHistory + Send + Sync>;

        let builder = StorageBuilder::new()
            .with_saver_arc(saver)
            .with_history_arc(history);

        let (saver, history) = builder.build();

        let result = crate::types::TestResult::default();
        <dyn crate::storage::SaveResult>::save(&*saver, &result).unwrap();
        let loaded = <dyn crate::storage::LoadHistory>::load_recent(&*history, 10).unwrap();
        assert_eq!(loaded.len(), 1);
    }

    /// Set up a run the way the CLI does, without a config file.
    fn from_flags(flags: &[&str]) -> Result<Orchestrator, Error> {
        use clap::Parser as _;
        let args = crate::cli::Args::parse_from([&["netspeed-cli"], flags].concat());
        let resolved = crate::config::resolve(&args, &crate::config::ConfigFile::Ignored).unwrap();
        Orchestrator::from_resolved(&args, resolved.config)
    }

    #[test]
    fn share_url_without_endpoint_fails_before_any_test_runs() {
        let error = from_flags(&["--share=url"])
            .err()
            .expect("--share=url without an endpoint must be rejected up front");
        assert!(
            error
                .to_string()
                .contains("--share=url requires a share endpoint"),
            "{error}"
        );
        assert!(crate::bin_errors::is_config_error(&error));
    }

    #[test]
    fn share_with_insecure_endpoint_is_rejected_up_front() {
        assert!(from_flags(&["--share", "--share-endpoint", "http://share.example"]).is_err());
    }

    #[test]
    fn plain_run_never_requests_sharing() {
        let orch = from_flags(&[]).unwrap();
        assert_eq!(orch.config().share().mode, None);
    }

    #[test]
    fn test_orchestrator_exposes_services() {
        let orch = from_flags(&[]).unwrap();
        let _services = orch.services();
    }

    // run_dry_run branch coverage — one test per conditional field.
    // We don't capture stderr; the goal is to exercise each branch without panic.
    fn dry_run_orch(
        output: OutputConfig,
        test: crate::config::TestSelection,
        network: crate::config::NetworkConfig,
    ) -> Orchestrator {
        let config = Config {
            output,
            test,
            network,
            ..Default::default()
        };
        orch_from_config(
            config,
            EarlyExitFlags {
                dry_run: true,
                ..default_early_exit()
            },
        )
    }

    #[test]
    fn test_dry_run_no_color_mode() {
        // NO_COLOR is set by the serial test suite; exercise the nc=true branch explicitly
        let orch = dry_run_orch(Default::default(), Default::default(), Default::default());
        orch.run_dry_run(); // must not panic
    }

    #[test]
    fn test_dry_run_quiet_branch() {
        let orch = dry_run_orch(
            OutputConfig {
                quiet: true,
                ..Default::default()
            },
            Default::default(),
            Default::default(),
        );
        orch.run_dry_run();
    }

    #[test]
    fn test_dry_run_no_download_branch() {
        let orch = dry_run_orch(
            Default::default(),
            crate::config::TestSelection {
                no_download: true,
                ..Default::default()
            },
            Default::default(),
        );
        orch.run_dry_run();
    }

    #[test]
    fn test_dry_run_no_upload_branch() {
        let orch = dry_run_orch(
            Default::default(),
            crate::config::TestSelection {
                no_upload: true,
                ..Default::default()
            },
            Default::default(),
        );
        orch.run_dry_run();
    }

    #[test]
    fn test_dry_run_single_stream_branch() {
        let orch = dry_run_orch(
            Default::default(),
            crate::config::TestSelection {
                single: true,
                ..Default::default()
            },
            Default::default(),
        );
        orch.run_dry_run();
    }

    #[test]
    #[ignore = "requires a bound local IP; tested in http::tests"]
    fn test_dry_run_source_ip_branch() {
        let orch = dry_run_orch(
            Default::default(),
            Default::default(),
            crate::config::NetworkConfig {
                source: Some("127.0.0.1:0".to_string()),
                ..Default::default()
            },
        );
        orch.run_dry_run();
    }

    #[test]
    #[ignore = "requires Rustls CryptoProvider; tested in http::tests"]
    fn test_dry_run_tls_version_branch() {
        let orch = dry_run_orch(
            Default::default(),
            Default::default(),
            crate::config::NetworkConfig {
                tls_version: Some("1.3".to_string()),
                ..Default::default()
            },
        );
        orch.run_dry_run();
    }

    #[test]
    #[ignore = "requires Rustls CryptoProvider; tested in http::tests"]
    fn test_dry_run_pin_certs_branch() {
        let orch = dry_run_orch(
            Default::default(),
            Default::default(),
            crate::config::NetworkConfig {
                pin_certs: true,
                ..Default::default()
            },
        );
        orch.run_dry_run();
    }
}
