// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Orchestrates the full speed test lifecycle.
//!
//! Delegates phase execution to the [`phases`](crate::phases) module,
//! which provides OCP via function-based phase definitions.

use crate::config::{Config, ConfigProvider, ConfigSource};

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
    pub(crate) show_config_path: bool,
    pub(crate) generate_completion: Option<crate::cli::ShellType>,
    pub(crate) history: bool,
    pub(crate) dry_run: bool,
    pub(crate) no_live_ui: bool,
}

impl EarlyExitFlags {
    pub(crate) fn from_args(args: &crate::cli::Args) -> Self {
        Self {
            show_config_path: args.show_config_path,
            generate_completion: args.generate_completion,
            history: args.history,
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

    /// Create a new orchestrator from CLI arguments.
    pub fn new(
        args: crate::cli::Args,
        file_config: Option<crate::config::File>,
    ) -> Result<Self, Error> {
        Self::from_loaded_file(args, file_config.unwrap_or_default().into())
    }

    /// Create a new orchestrator from CLI arguments and the config file as it was read,
    /// reporting the file's problems on stderr. Its errors fail in strict mode; an invalid
    /// TLS setting always fails.
    pub fn from_loaded_file(
        args: crate::cli::Args,
        loaded: crate::config::LoadedFile,
    ) -> Result<Self, Error> {
        Self::new_with_mode(args, loaded, false)
    }

    pub(crate) fn new_for_library(args: crate::cli::Args) -> Result<Self, Error> {
        Self::new_with_mode(args, crate::config::File::default().into(), true)
    }

    fn new_with_mode(
        args: crate::cli::Args,
        loaded: crate::config::LoadedFile,
        library_api: bool,
    ) -> Result<Self, Error> {
        let source = ConfigSource::from_args(&args);
        let crate::config::LoadedFile {
            file,
            report,
            invalid_tls_setting,
        } = loaded;

        // `validate_and_report` repeats the profile warning returned here.
        let (config, _) = Config::from_args_with_file(&source, Some(file.clone()));
        let report = report.merge(config.validate_and_report(&source, Some(file)));

        if !library_api {
            for warning in &report.warnings {
                eprintln!("Warning: {warning}");
            }
            for error in &report.errors {
                eprintln!("Error: {error}");
            }
        }

        if invalid_tls_setting {
            return Err(Error::context(
                "Invalid TLS setting in the config file; refusing to continue without it",
            ));
        }
        if config.strict() && !report.valid {
            return Err(Error::Context {
                msg: "Configuration validation failed".to_string(),
                source: None,
            });
        }

        let early_exit = EarlyExitFlags::from_args(&args);
        Self::from_config_with_mode(config, early_exit, library_api)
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
        // The raw TCP transport connects without binding a source address, so
        // `--source` would be silently ignored. Refuse instead of measuring the
        // wrong interface.
        if config.source().is_some() && config.protocol() != crate::cli::TransportType::Http {
            return Err(Error::context(
                "--source is only supported with --protocol http; the raw TCP transport cannot bind a source address",
            ));
        }

        // Fail before a long measurement if `--share` cannot work.
        crate::share::preflight(config.share())?;
        if let Some(url) = config.server_url() {
            crate::servers::server_from_url(url)?;
        }
        if let Some(url) = config.probe_url() {
            crate::probe::normalize_url(url)?;
            // The Probe serves HTTP only; refuse instead of silently measuring another path.
            if config.protocol() != crate::cli::TransportType::Http {
                return Err(Error::context(
                    "--probe-url is only supported with --protocol http (the default)",
                ));
            }
        }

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
        let profile = UserProfile::from_name(self.cfg().profile().unwrap_or("power-user"))
            .unwrap_or(UserProfile::PowerUser);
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
            if !matches!(
                output_format,
                OutputFormat::Json
                    | OutputFormat::Jsonl
                    | OutputFormat::Detailed { minimal: true, .. }
            ) {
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
            if !matches!(
                output_format,
                OutputFormat::Json | OutputFormat::Jsonl | OutputFormat::Csv { .. }
            ) {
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
                output_format.format(result, self.cfg().bytes())?;
            }
        }
        Ok(())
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
            None => "Detailed (default)",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ConfigSource, OutputSource};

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

    fn orch_from_source(source: &ConfigSource, early_exit: EarlyExitFlags) -> Orchestrator {
        let config = Config::from_source(source);
        Orchestrator::from_config(config, early_exit).unwrap()
    }

    fn default_early_exit() -> EarlyExitFlags {
        EarlyExitFlags {
            show_config_path: false,
            generate_completion: None,
            history: false,
            dry_run: false,
            no_live_ui: false,
        }
    }

    #[test]
    fn test_source_address_rejected_for_non_http_protocols() {
        for protocol in [
            crate::cli::TransportType::Raw,
            crate::cli::TransportType::Auto,
        ] {
            let mut source = ConfigSource::default();
            source.network.source = Some("127.0.0.1".into());
            source.network.protocol = Some(protocol);
            let err = Orchestrator::from_config(Config::from_source(&source), default_early_exit())
                .err()
                .expect("--source with a non-HTTP protocol must be rejected");
            assert!(err.to_string().contains("--source"), "{err}");
        }

        let mut source = ConfigSource::default();
        source.network.source = Some("127.0.0.1".into());
        source.network.protocol = Some(crate::cli::TransportType::Http);
        assert!(
            Orchestrator::from_config(Config::from_source(&source), default_early_exit()).is_ok()
        );
    }

    #[test]
    fn test_orchestrator_creation() {
        let source = ConfigSource::default();
        let config = Config::from_source(&source);
        let orch = Orchestrator::from_config(config, default_early_exit());
        assert!(orch.is_ok());
    }

    #[test]
    fn test_is_verbose_default() {
        let source = ConfigSource::default();
        let orch = orch_from_source(&source, default_early_exit());
        assert!(orch.is_verbose());
    }

    #[test]
    fn test_is_verbose_quiet() {
        let source = ConfigSource {
            output: OutputSource {
                quiet: Some(true),
                ..Default::default()
            },
            ..Default::default()
        };
        let orch = orch_from_source(&source, default_early_exit());
        assert!(!orch.is_verbose());
    }

    #[test]
    fn live_progress_respects_explicit_disable_and_machine_formats() {
        let config = Config::from_source(&ConfigSource::default());
        let mut flags = default_early_exit();
        flags.no_live_ui = true;
        let orch = Orchestrator::from_config(config, flags).unwrap();
        assert!(!orch.is_progress_enabled());

        let source = ConfigSource {
            output: OutputSource {
                format: Some(crate::config::Format::Json),
                ..Default::default()
            },
            ..Default::default()
        };
        let orch = orch_from_source(&source, default_early_exit());
        assert!(!orch.is_progress_enabled());

        let source = ConfigSource {
            output: OutputSource {
                minimal: Some(true),
                ..Default::default()
            },
            ..Default::default()
        };
        let orch = orch_from_source(&source, default_early_exit());
        assert!(!orch.is_progress_enabled());
    }

    #[test]
    fn test_is_simple_mode_default() {
        let source = ConfigSource::default();
        let orch = orch_from_source(&source, default_early_exit());
        assert!(!orch.is_simple_mode());
    }

    #[test]
    fn test_is_simple_mode_simple() {
        let source = ConfigSource {
            output: OutputSource {
                simple: Some(true),
                ..Default::default()
            },
            ..Default::default()
        };
        let orch = orch_from_source(&source, default_early_exit());
        assert!(orch.is_simple_mode());
    }

    #[test]
    fn test_dry_run_succeeds() {
        let source = ConfigSource::default();
        let early_exit = EarlyExitFlags {
            dry_run: true,
            ..default_early_exit()
        };
        let orch = orch_from_source(&source, early_exit);
        orch.run_dry_run();
    }

    #[test]
    fn test_early_exit_flags_default() {
        let flags = default_early_exit();
        assert!(!flags.show_config_path);
        assert!(flags.generate_completion.is_none());
        assert!(!flags.history);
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

    #[test]
    fn share_url_without_endpoint_fails_before_any_test_runs() {
        use clap::Parser as _;
        let args = crate::cli::Args::parse_from(["netspeed-cli", "--share=url"]);
        // Isolate from any config file on the machine running the tests.
        let error = Orchestrator::new(args, Some(crate::config::File::default()))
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
        use clap::Parser as _;
        let args = crate::cli::Args::parse_from([
            "netspeed-cli",
            "--share",
            "--share-endpoint",
            "http://share.example",
        ]);
        assert!(Orchestrator::new(args, Some(crate::config::File::default())).is_err());
    }

    #[test]
    fn plain_run_never_requests_sharing() {
        use clap::Parser as _;
        let args = crate::cli::Args::parse_from(["netspeed-cli"]);
        let orch = Orchestrator::new(args, Some(crate::config::File::default())).unwrap();
        assert_eq!(orch.config().share().mode, None);
    }

    #[test]
    fn test_orchestrator_exposes_services() {
        let args = crate::cli::Args::default();
        let orch = Orchestrator::new(args, None).unwrap();
        let _services = orch.services();
    }

    // run_dry_run branch coverage — one test per conditional field.
    // We don't capture stderr; the goal is to exercise each branch without panic.
    fn dry_run_orch(
        output: OutputSource,
        test: crate::config::TestSource,
        network: crate::config::NetworkSource,
    ) -> Orchestrator {
        let source = ConfigSource {
            output,
            test,
            network,
            ..Default::default()
        };
        orch_from_source(
            &source,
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
            OutputSource {
                quiet: Some(true),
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
            crate::config::TestSource {
                no_download: Some(true),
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
            crate::config::TestSource {
                no_upload: Some(true),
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
            crate::config::TestSource {
                single: Some(true),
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
            crate::config::NetworkSource {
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
            crate::config::NetworkSource {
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
            crate::config::NetworkSource {
                pin_certs: Some(true),
                ..Default::default()
            },
        );
        orch.run_dry_run();
    }
}
