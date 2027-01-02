// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Phase definitions for the speed test lifecycle.
//!
//! ## Design
//!
//! - [`PhaseContext`] — shared state with private fields (ISP: clients use accessors)
//! - [`PhaseOutcome`] — result of phase execution  
//! - Each phase is an async function that takes (orch, ctx)
//! - [`PhaseExecutor`] — runs phases in sequence

use crate::error::Error;
use crate::presentation::Presentation;
use crate::services::Services;
use crate::theme::Colors;
use futures::future::BoxFuture;

use crate::orchestrator::Orchestrator;
use crate::task_runner::TestRunResult;
use crate::types::Server;

/// Named result from a ping/latency test — replaces the positional tuple.
#[derive(Debug, Clone)]
pub struct PingResult {
    pub latency_ms: f64,
    pub jitter_ms: f64,
    pub packet_loss_pct: f64,
    pub samples: Vec<f64>,
}

/// Context passed between phases — holds all data accumulated during execution.
pub struct PhaseContext {
    client_location: Option<crate::types::ClientLocation>,
    client_ip: Option<String>,
    server: Option<Server>,
    probe: Option<crate::types::ProbeTarget>,
    ping_result: Option<PingResult>,
    download_result: Option<TestRunResult>,
    upload_result: Option<TestRunResult>,
    list_printed: bool,
    elapsed: Option<std::time::Duration>,
    started: std::time::Instant,
    services: std::sync::Arc<dyn Services>,
    live: Option<crate::live::LiveSink>,
}

impl PhaseContext {
    /// Create a new context with the given services.
    pub fn new(services: std::sync::Arc<dyn Services>) -> Self {
        Self {
            client_location: None,
            client_ip: None,
            server: None,
            probe: None,
            ping_result: None,
            download_result: None,
            upload_result: None,
            list_printed: false,
            elapsed: None,
            started: std::time::Instant::now(),
            services,
            live: None,
        }
    }

    pub(crate) fn finish_live(&mut self, state: crate::live::RunState) {
        if let Some(live) = self.live.take() {
            live.handle().finish(state);
            drop(live);
        }
    }

    // === New setter/taker methods for encapsulation ===

    /// Take the server (removes from context).
    pub fn take_server(&mut self) -> Option<Server> {
        self.server.take()
    }

    /// Set the server.
    pub fn set_server(&mut self, server: Server) {
        self.server = Some(server);
    }

    /// Record the verified Netspeed Probe (`--probe-url`) being measured.
    pub fn set_probe(&mut self, probe: crate::types::ProbeTarget) {
        self.probe = Some(probe);
    }

    /// Take the verified Probe, if this run measures one.
    pub fn take_probe(&mut self) -> Option<crate::types::ProbeTarget> {
        self.probe.take()
    }

    /// Set client IP.
    pub fn set_client_ip(&mut self, ip: String) {
        self.client_ip = Some(ip);
    }

    /// Set client location.
    pub fn set_client_location(&mut self, location: Option<crate::types::ClientLocation>) {
        self.client_location = location;
    }

    /// Set ping result.
    pub fn set_ping_result(&mut self, result: PingResult) {
        self.ping_result = Some(result);
    }

    /// Take ping result.
    pub fn take_ping_result(&mut self) -> Option<PingResult> {
        self.ping_result.take()
    }

    /// Set download result.
    pub fn set_download_result(&mut self, result: TestRunResult) {
        self.download_result = Some(result);
    }

    /// Take download result.
    pub fn take_download_result(&mut self) -> Option<TestRunResult> {
        self.download_result.take()
    }

    /// Set upload result.
    pub fn set_upload_result(&mut self, result: TestRunResult) {
        self.upload_result = Some(result);
    }

    /// Take upload result.
    pub fn take_upload_result(&mut self) -> Option<TestRunResult> {
        self.upload_result.take()
    }

    /// Mark list as printed.
    pub fn set_list_printed(&mut self) {
        self.list_printed = true;
    }
}

impl std::fmt::Debug for PhaseContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PhaseContext")
            .field("client_location", &self.client_location)
            .field("client_ip", &self.client_ip)
            .field("server", &self.server)
            .field("ping_result", &self.ping_result)
            .field("download_result", &self.download_result)
            .field("upload_result", &self.upload_result)
            .field("list_printed", &self.list_printed)
            .field("elapsed", &self.elapsed)
            .field("services", &"dyn Services")
            .finish()
    }
}

/// Phase outcome.
#[derive(Debug)]
pub enum PhaseOutcome {
    PhaseCompleted,
    PhaseEarlyExit,
    PhaseError(Error),
}

/// Async phase function signature.
pub type PhaseFn =
    for<'a> fn(&'a Orchestrator, &'a mut PhaseContext) -> BoxFuture<'a, PhaseOutcome>;

impl Default for PhaseExecutor {
    fn default() -> Self {
        Self::new()
    }
}

pub struct PhaseExecutor {
    phases: Vec<PhaseFn>,
}

impl PhaseExecutor {
    pub fn new() -> Self {
        Self { phases: Vec::new() }
    }

    pub fn register(mut self, phase: PhaseFn) -> Self {
        self.phases.push(phase);
        self
    }

    pub async fn execute_all(&self, orch: &Orchestrator) -> Result<(), Error> {
        let mut ctx = PhaseContext::new(orch.services_arc());
        for phase in &self.phases {
            let outcome = phase(orch, &mut ctx).await;
            match outcome {
                PhaseOutcome::PhaseCompleted => {}
                PhaseOutcome::PhaseEarlyExit => {
                    ctx.finish_live(crate::live::RunState::Completed);
                    return Ok(());
                }
                PhaseOutcome::PhaseError(e) => {
                    ctx.finish_live(crate::live::RunState::Failed);
                    return Err(e);
                }
            }
        }
        ctx.finish_live(crate::live::RunState::Completed);
        Ok(())
    }
}

pub type PhaseResults = (
    Option<PingResult>,
    Option<TestRunResult>,
    Option<TestRunResult>,
);

/// PhaseContext accessor methods.
impl PhaseContext {
    pub fn client_location(&self) -> Option<&crate::types::ClientLocation> {
        self.client_location.as_ref()
    }

    pub fn client_ip(&self) -> Option<&str> {
        self.client_ip.as_deref()
    }

    pub fn server(&self) -> Option<&Server> {
        self.server.as_ref()
    }

    pub fn ping_result(&self) -> Option<&PingResult> {
        self.ping_result.as_ref()
    }

    pub fn download_result(&self) -> Option<&TestRunResult> {
        self.download_result.as_ref()
    }

    pub fn upload_result(&self) -> Option<&TestRunResult> {
        self.upload_result.as_ref()
    }

    pub fn is_list_printed(&self) -> bool {
        self.list_printed
    }

    pub fn elapsed(&self) -> Option<std::time::Duration> {
        self.elapsed
    }

    pub fn services(&self) -> &dyn Services {
        self.services.as_ref()
    }

    pub fn services_arc(&self) -> std::sync::Arc<dyn Services> {
        self.services.clone()
    }

    pub fn with_client_ip(mut self, ip: impl Into<String>) -> Self {
        self.client_ip = Some(ip.into());
        self
    }

    pub fn with_client_location(mut self, location: crate::types::ClientLocation) -> Self {
        self.client_location = Some(location);
        self
    }

    pub fn with_server(mut self, server: Server) -> Self {
        self.server = Some(server);
        self
    }

    pub fn with_ping_result(mut self, ping: PingResult) -> Self {
        self.ping_result = Some(ping);
        self
    }

    pub fn with_download_result(mut self, result: TestRunResult) -> Self {
        self.download_result = Some(result);
        self
    }

    pub fn with_upload_result(mut self, result: TestRunResult) -> Self {
        self.upload_result = Some(result);
        self
    }

    pub fn mark_list_printed(&mut self) {
        self.list_printed = true;
    }

    pub fn set_elapsed(&mut self, elapsed: std::time::Duration) {
        self.elapsed = Some(elapsed);
    }

    pub fn take_results(&mut self) -> PhaseResults {
        let ping = self.ping_result.take();
        let download = self.download_result.take();
        let upload = self.upload_result.take();
        (ping, download, upload)
    }

    pub fn with_services(mut self, services: std::sync::Arc<dyn Services>) -> Self {
        self.services = services;
        self
    }
}

// ============================================================================
// Phase Implementations (use task_runner for async operations)
// ============================================================================

pub(crate) fn run_early_exit<'a>(
    orch: &'a Orchestrator,
    _ctx: &'a mut PhaseContext,
) -> BoxFuture<'a, PhaseOutcome> {
    let early_exit = orch.early_exit().clone();
    Box::pin(async move {
        // early_exit already cloned above

        if let Some(shell) = early_exit.generate_completion {
            let shell_name = match shell {
                crate::cli::ShellType::Bash => "netspeed-cli.bash",
                crate::cli::ShellType::Zsh => "_netspeed-cli",
                crate::cli::ShellType::Fish => "netspeed-cli.fish",
                crate::cli::ShellType::PowerShell => "_netspeed-cli.ps1",
                crate::cli::ShellType::Elvish => "netspeed-cli.elv",
            };
            eprintln!("Shell completions for {shell:?}: {shell_name}");
            return PhaseOutcome::PhaseEarlyExit;
        }

        if early_exit.dry_run {
            orch.run_dry_run();
            PhaseOutcome::PhaseEarlyExit
        } else {
            PhaseOutcome::PhaseCompleted
        }
    })
}

pub(crate) fn run_header<'a>(
    orch: &'a Orchestrator,
    _ctx: &'a mut PhaseContext,
) -> BoxFuture<'a, PhaseOutcome> {
    Box::pin(async move {
        if let Some(handle) = orch.take_interactive_handle() {
            _ctx.live = Some(crate::live::LiveSink::External(handle));
        } else if orch.is_progress_enabled() {
            _ctx.live = crate::live::Session::start(orch.config().bytes(), orch.config().theme())
                .map(crate::live::LiveSink::Owned);
        }
        if orch.is_verbose() && _ctx.live.is_none() {
            let version = env!("CARGO_PKG_VERSION");
            let target = if orch.config().probe_url().is_some() {
                "Netspeed Probe"
            } else {
                "speedtest.net"
            };
            let nc = crate::terminal::no_color();
            let theme = orch.config().theme();
            eprintln!();
            if nc {
                eprintln!("  netspeed-cli v{version}  ·  {target}");
                eprintln!();
            } else {
                eprintln!(
                    "  {} v{}  {}  {}",
                    Colors::header("NetSpeed CLI", theme),
                    version,
                    Colors::dimmed("·", theme),
                    Colors::muted(target, theme)
                );
                eprintln!();
            }
        }
        PhaseOutcome::PhaseCompleted
    })
}

pub(crate) fn run_server_discovery<'a>(
    orch: &'a Orchestrator,
    ctx: &'a mut PhaseContext,
) -> BoxFuture<'a, PhaseOutcome> {
    let is_verbose = orch.is_verbose() && ctx.live.is_none();
    if let Some(live) = &ctx.live {
        live.handle().phase(crate::live::Phase::DiscoveringServers);
    }

    Box::pin(async move {
        // Discover servers asynchronously using injected service
        let live = ctx.live.as_ref().map(|session| session.handle());
        let report = |message: &str| {
            if let Some(handle) = &live {
                handle.warning(message);
            } else {
                orch.presentation()
                    .warning(&crate::terminal::sanitize_display_text(message, 240));
            }
        };
        // A Probe replaces discovery entirely and never falls back to speedtest.net:
        // one identity request to the explicit endpoint, nothing else.
        if let Some(url) = orch.config().probe_url() {
            let verified = match crate::probe::normalize_url(url) {
                Ok(normalized) => crate::probe::verify(orch.http_client(), &normalized).await,
                Err(e) => Err(e),
            };
            return match verified {
                Ok(target) => {
                    let server = crate::probe::server_for(&target);
                    if let Some(live) = &ctx.live {
                        live.handle()
                            .context(format!("{} · {}", server.sponsor, server.name));
                    }
                    ctx.set_server(server);
                    ctx.set_probe(target);
                    PhaseOutcome::PhaseCompleted
                }
                Err(e) => PhaseOutcome::PhaseError(e),
            };
        }
        // An explicit server replaces discovery entirely: no speedtest.net requests.
        if let Some(url) = orch.config().server_url() {
            return match crate::servers::server_from_url(url) {
                Ok(server) => {
                    if let Some(live) = &ctx.live {
                        live.handle().context(server.name.clone());
                    }
                    ctx.set_server(server);
                    PhaseOutcome::PhaseCompleted
                }
                Err(e) => PhaseOutcome::PhaseError(e),
            };
        }
        let result = ctx
            .services()
            .server_service()
            .fetch_servers_with_warnings(&report)
            .await;
        let (mut servers, client_location) = match result {
            Ok((servers, location)) => (servers, location),
            Err(e) => return PhaseOutcome::PhaseError(e),
        };
        ctx.set_client_location(client_location);

        if orch.config().list() {
            if let Err(e) = crate::formatter::format_list(&servers, orch.config().theme()) {
                return PhaseOutcome::PhaseError(e.into());
            }
            ctx.set_list_printed();
            return PhaseOutcome::PhaseEarlyExit;
        }

        if !orch.config().server_ids().is_empty() {
            servers.retain(|s| orch.config().server_ids().contains(&s.id));
        }
        if !orch.config().exclude_ids().is_empty() {
            servers.retain(|s| !orch.config().exclude_ids().contains(&s.id));
        }

        if servers.is_empty() {
            return PhaseOutcome::PhaseError(crate::error::Error::ServerNotFound(
                "No servers match your criteria.".to_string(),
            ));
        }

        let server = match ctx
            .services()
            .server_service()
            .select_reachable(&servers, ctx.client_location().is_some())
            .await
        {
            Ok(s) => s,
            Err(e) => return PhaseOutcome::PhaseError(e),
        };

        if is_verbose {
            let dist = crate::common::format_distance(server.distance);
            let sponsor = crate::terminal::sanitize_display_text(&server.sponsor, 32);
            let name = crate::terminal::sanitize_display_text(&server.name, 32);
            let country = crate::terminal::sanitize_display_text(&server.country, 24);
            eprintln!();
            let theme = orch.config().theme();
            if crate::terminal::no_color() {
                eprintln!("  Server:   {sponsor} ({name})");
                eprintln!("  Location: {country} ({dist})");
            } else {
                eprintln!(
                    "  {}   {} ({})",
                    Colors::dimmed("Server:", theme),
                    Colors::bold(&sponsor, theme),
                    name
                );
                eprintln!(
                    "  {} {} ({dist})",
                    Colors::dimmed("Location:", theme),
                    country
                );
            }
            eprintln!();
        }

        if let Some(live) = &ctx.live {
            live.handle()
                .context(format!("{} · {}", server.sponsor, server.country));
        }
        ctx.set_server(server);
        PhaseOutcome::PhaseCompleted
    })
}

pub(crate) fn run_ip_discovery<'a>(
    orch: &'a Orchestrator,
    ctx: &'a mut PhaseContext,
) -> BoxFuture<'a, PhaseOutcome> {
    Box::pin(async move {
        // `--server-url` runs against a controlled host and makes no third-party requests.
        if orch.config().server_url().is_some() || orch.config().probe_url().is_some() {
            return PhaseOutcome::PhaseCompleted;
        }
        let is_verbose = orch.is_verbose();
        let result = ctx.services().ip_service().discover_ip().await;
        match result {
            Ok(ip) => ctx.set_client_ip(ip),
            Err(e) => {
                if is_verbose {
                    let message = format!("Warning: Could not discover client IP: {e}");
                    if let Some(live) = &ctx.live {
                        live.handle().warning(&message);
                    } else {
                        orch.presentation().warning(&message);
                    }
                }
            }
        }
        PhaseOutcome::PhaseCompleted
    })
}

pub(crate) fn run_ping<'a>(
    orch: &'a Orchestrator,
    ctx: &'a mut PhaseContext,
) -> BoxFuture<'a, PhaseOutcome> {
    let no_download = orch.config().no_download();
    let no_upload = orch.config().no_upload();
    if no_download && no_upload {
        if let Some(live) = &ctx.live {
            live.handle().latency_skipped();
        }
        return Box::pin(async { PhaseOutcome::PhaseCompleted });
    }

    let server = match ctx.take_server() {
        Some(s) => s,
        None => {
            return Box::pin(async {
                PhaseOutcome::PhaseError(crate::error::Error::context("No server selected"))
            });
        }
    };

    if let Some(live) = &ctx.live {
        live.handle().phase(crate::live::Phase::MeasuringLatency);
    }

    let services = ctx.services_arc();

    Box::pin(async move {
        let result = services.server_service().ping_server(&server).await;
        let ping_result = match result {
            Ok(r) => r,
            Err(e) => return PhaseOutcome::PhaseError(e),
        };

        if let Some(live) = &ctx.live {
            live.handle().context(format!(
                "{} · {} · Latency {:.2} ms · Jitter {:.2} ms",
                server.sponsor, server.name, ping_result.0, ping_result.1
            ));
            live.handle()
                .latency_measured(ping_result.0, Some(ping_result.1));
        }
        ctx.set_ping_result(PingResult {
            latency_ms: ping_result.0,
            jitter_ms: ping_result.1,
            packet_loss_pct: ping_result.2,
            samples: ping_result.3,
        });
        // Put server back for download/upload phases
        ctx.set_server(server);
        PhaseOutcome::PhaseCompleted
    })
}

/// Where a transfer phase sends its warnings.
fn transfer_output(orch: &Orchestrator, ctx: &PhaseContext) -> Presentation {
    if let Some(live) = &ctx.live {
        Presentation::Live(live.handle())
    } else {
        orch.presentation()
    }
}

/// What the live progress bar can measure the transfer against, from its termination policy.
fn transfer_progress_basis(orch: &Orchestrator) -> crate::live::ProgressBasis {
    match orch.config().termination_policy() {
        crate::transport::TerminationPolicy::Duration(d) => {
            crate::live::ProgressBasis::Duration(d.as_secs_f64())
        }
        crate::transport::TerminationPolicy::MaxBytes(_) => crate::live::ProgressBasis::Bytes,
        crate::transport::TerminationPolicy::Unlimited => crate::live::ProgressBasis::Unknown,
    }
}

pub(crate) fn run_download<'a>(
    orch: &'a Orchestrator,
    ctx: &'a mut PhaseContext,
) -> BoxFuture<'a, PhaseOutcome> {
    let single = orch.config().single();
    let show_progress = false;
    let protocol = orch.config().protocol();

    Box::pin(async move {
        if orch.config().no_download() {
            if let Some(live) = &ctx.live {
                live.handle().transfer_finished(false, None);
            }
            return PhaseOutcome::PhaseCompleted;
        }

        let server = match ctx.take_server() {
            Some(s) => s,
            None => {
                return PhaseOutcome::PhaseError(crate::error::Error::context(
                    "No server selected",
                ));
            }
        };

        if let Some(live) = &ctx.live {
            live.handle().phase(crate::live::Phase::TestingDownload);
            live.handle()
                .set_transfer_target(transfer_progress_basis(orch));
        }
        let client = orch.http_client();
        let transport = crate::transport::create_transport(protocol, client.clone());
        if protocol == crate::cli::TransportType::Raw {
            if let Err(e) = transport.check_availability(&server).await {
                return PhaseOutcome::PhaseError(crate::error::Error::context(format!(
                    "raw TCP transport unavailable: {e}"
                )));
            }
        }
        let mut transfer_config = crate::transport::TransferConfig::from_policy(
            crate::test_config::TestConfig::stream_count_for(single),
            orch.config().termination_policy(),
        );
        transfer_config.stall_timeout = std::time::Duration::from_secs(orch.config().timeout());
        let sample_interval_ms = crate::test_config::TestConfig::default().sample_interval_ms;

        match crate::task_runner::run_bandwidth_test_presented(
            client.clone(),
            &server,
            "Download",
            show_progress,
            orch.config().theme(),
            orch.config().bytes(),
            transfer_output(orch, ctx),
            |progress| transport.download(&server, &transfer_config, progress, sample_interval_ms),
        )
        .await
        {
            Ok(result) => {
                if let Some(live) = &ctx.live {
                    live.handle()
                        .transfer_finished(false, Some(result.avg_bps / 1_000_000.0));
                }
                ctx.set_download_result(result);
                // Put server back for upload phase
                ctx.set_server(server);
                PhaseOutcome::PhaseCompleted
            }
            Err(e) => PhaseOutcome::PhaseError(e),
        }
    })
}

pub(crate) fn run_upload<'a>(
    orch: &'a Orchestrator,
    ctx: &'a mut PhaseContext,
) -> BoxFuture<'a, PhaseOutcome> {
    let single = orch.config().single();
    let show_progress = false;
    let protocol = orch.config().protocol();

    Box::pin(async move {
        if orch.config().no_upload() {
            if let Some(live) = &ctx.live {
                live.handle().transfer_finished(true, None);
            }
            return PhaseOutcome::PhaseCompleted;
        }

        let server = match ctx.take_server() {
            Some(s) => s,
            None => {
                return PhaseOutcome::PhaseError(crate::error::Error::context(
                    "No server selected",
                ));
            }
        };

        if let Some(live) = &ctx.live {
            live.handle().phase(crate::live::Phase::TestingUpload);
            live.handle()
                .set_transfer_target(transfer_progress_basis(orch));
        }
        let client = orch.http_client();
        let transport = crate::transport::create_transport(protocol, client.clone());
        if protocol == crate::cli::TransportType::Raw {
            if let Err(e) = transport.check_availability(&server).await {
                return PhaseOutcome::PhaseError(crate::error::Error::context(format!(
                    "raw TCP transport unavailable: {e}"
                )));
            }
        }
        let transfer_config = crate::transport::TransferConfig::from_policy(
            crate::test_config::TestConfig::stream_count_for(single),
            orch.config().termination_policy(),
        );
        let sample_interval_ms = crate::test_config::TestConfig::default().sample_interval_ms;

        match crate::task_runner::run_bandwidth_test_presented(
            client.clone(),
            &server,
            "Upload",
            show_progress,
            orch.config().theme(),
            orch.config().bytes(),
            transfer_output(orch, ctx),
            |progress| transport.upload(&server, &transfer_config, progress, sample_interval_ms),
        )
        .await
        {
            Ok(result) => {
                if let Some(live) = &ctx.live {
                    live.handle()
                        .transfer_finished(true, Some(result.avg_bps / 1_000_000.0));
                }
                ctx.set_upload_result(result);
                // Put server back for result phase
                ctx.set_server(server);
                PhaseOutcome::PhaseCompleted
            }
            Err(e) => PhaseOutcome::PhaseError(e),
        }
    })
}

pub(crate) fn run_result<'a>(
    orch: &'a Orchestrator,
    ctx: &'a mut PhaseContext,
) -> BoxFuture<'a, PhaseOutcome> {
    Box::pin(async move {
        if let Some(live) = &ctx.live {
            live.handle().phase(crate::live::Phase::Finalizing);
        }
        ctx.finish_live(crate::live::RunState::Completed);
        // Take server info before taking results
        let Some(server) = ctx.take_server() else {
            return PhaseOutcome::PhaseCompleted;
        };
        // Host and ISP are only needed by `--share`; they are not part of `TestResult`
        // so default output stays unchanged.
        let share_context = crate::share::ShareContext::new(
            &server,
            ctx.client_location().and_then(|l| l.isp.as_deref()),
        );
        let server_info = crate::types::ServerInfo {
            id: server.id.clone(),
            name: server.name.clone(),
            sponsor: server.sponsor.clone(),
            country: server.country.clone(),
            distance: server.distance,
        };

        let (ping_result, download_result, upload_result) = ctx.take_results();

        let (ping, jitter, packet_loss, ping_samples) = match ping_result {
            Some(r) => (
                Some(r.latency_ms),
                Some(r.jitter_ms),
                Some(r.packet_loss_pct),
                r.samples,
            ),
            None => (None, None, None, Vec::new()),
        };

        let dl_result = download_result.unwrap_or_default();
        let ul_result = upload_result.unwrap_or_default();

        let mut result = crate::types::TestResult::from_test_runs(
            server_info,
            ping,
            jitter,
            packet_loss,
            &ping_samples,
            &dl_result,
            &ul_result,
            ctx.client_ip().map(|s| s.to_string()),
            ctx.client_location().cloned(),
        );
        result.probe = ctx.take_probe();

        let config = orch.config();
        result.phases = crate::types::TestPhases {
            ping: if config.no_download() && config.no_upload() {
                crate::types::PhaseResult::skipped("both bandwidth phases disabled")
            } else {
                crate::types::PhaseResult::completed()
            },
            download: if config.no_download() {
                crate::types::PhaseResult::skipped("disabled by user")
            } else {
                crate::types::PhaseResult::for_transfer(&dl_result)
            },
            upload: if config.no_upload() {
                crate::types::PhaseResult::skipped("disabled by user")
            } else {
                crate::types::PhaseResult::for_transfer(&ul_result)
            },
        };

        let elapsed = ctx.started.elapsed();
        ctx.set_elapsed(elapsed);
        // Delegate to orchestrator for output
        let output = orch.output_results(&mut result, &dl_result, &ul_result, elapsed);
        if let Err(e) = orch.record_result(result.clone()) {
            return PhaseOutcome::PhaseError(e);
        }
        if !orch.is_library_api() && config.should_save_history() {
            if let Err(e) = orch.saver().save(&result) {
                orch.presentation()
                    .warning(&format!("Warning: Failed to save test result: {e}"));
            }
        }

        if let Err(e) = output {
            return PhaseOutcome::PhaseError(e);
        }

        // Opt-in sharing: nothing is uploaded or written unless `--share` was passed.
        if config.share().mode.is_some() && !orch.is_library_api() {
            if let Err(e) = crate::share::run(
                config.share(),
                &result,
                &share_context,
                orch.http_client(),
                std::time::Duration::from_secs(config.timeout()),
                &mut |line| orch.presentation().warning(line),
            )
            .await
            {
                return PhaseOutcome::PhaseError(e);
            }
        }

        PhaseOutcome::PhaseCompleted
    })
}

// ============================================================================
// Default Phase Registry
// ============================================================================

pub fn create_default_executor() -> PhaseExecutor {
    PhaseExecutor::new()
        .register(run_early_exit)
        .register(run_header)
        .register(run_server_discovery)
        .register(run_ip_discovery)
        .register(run_ping)
        .register(run_download)
        .register(run_upload)
        .register(run_result)
}

/// Run all phases in order.
pub async fn run_all_phases(orch: &Orchestrator) -> Result<(), Error> {
    let executor = create_default_executor();
    executor.execute_all(orch).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    struct LocalDiscovery {
        server: Server,
        client: reqwest::Client,
    }
    #[async_trait::async_trait]
    impl crate::services::ServerFetcher for LocalDiscovery {
        async fn fetch_servers(
            &self,
        ) -> Result<(Vec<Server>, Option<crate::types::ClientLocation>), Error> {
            Ok((vec![self.server.clone()], None))
        }
    }
    #[async_trait::async_trait]
    impl crate::services::ServerPinger for LocalDiscovery {
        async fn ping_server(&self, server: &Server) -> Result<(f64, f64, f64, Vec<f64>), Error> {
            crate::servers::ping_test(&self.client, server).await
        }
    }
    impl crate::services::ServerSelector for LocalDiscovery {
        fn select_best(&self, servers: &[Server]) -> Result<Server, Error> {
            crate::servers::select_best_server(servers)
        }
    }
    impl crate::services::ServerService for LocalDiscovery {}
    struct LocalIp;
    #[async_trait::async_trait]
    impl crate::services::IpDiscoverer for LocalIp {
        async fn discover_ip(&self) -> Result<String, Error> {
            Ok("127.0.0.1".into())
        }
    }

    #[tokio::test]
    async fn no_history_keeps_primary_and_backup_untouched() {
        use clap::Parser;
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("history.json");
        let backup = path.with_extension("json.bak");
        let mut seed = crate::types::TestResult::default();
        seed.server.distance = 1.0;
        crate::history::save_result_to_path(&seed, &path).unwrap();
        seed.server.name = "next result".into();
        crate::history::save_result_to_path(&seed, &path).unwrap();
        let primary_before = std::fs::read(&path).unwrap();
        let backup_before = std::fs::read(&backup).unwrap();

        let args = crate::cli::Args::parse_from([
            "netspeed-cli",
            "--no-history",
            "--no-upload",
            "--no-download",
            "--minimal",
        ]);
        let config = crate::config::resolve(&args, &crate::config::ConfigFile::Ignored)
            .unwrap()
            .config;
        let orch = Orchestrator::from_config_with_storage(
            config,
            crate::orchestrator::EarlyExitFlags::from_args(&args),
            crate::orchestrator::StorageBuilder::new()
                .with_saver(crate::storage::FileStorage::with_path(path.clone())),
        )
        .unwrap();
        let mut context = PhaseContext::new(orch.services_arc()).with_server(Server {
            id: "fixture".into(),
            url: String::new(),
            name: "fixture".into(),
            sponsor: String::new(),
            country: String::new(),
            lat: 0.0,
            lon: 0.0,
            distance: 0.0,
        });
        assert!(matches!(
            run_result(&orch, &mut context).await,
            PhaseOutcome::PhaseCompleted
        ));
        assert_eq!(std::fs::read(path).unwrap(), primary_before);
        assert_eq!(std::fs::read(backup).unwrap(), backup_before);
    }

    #[tokio::test]
    #[ignore = "requires local socket binding"]
    async fn socket_regression_production_orchestration() {
        use crate::storage::LoadHistory;
        use wiremock::matchers::{method, path_regex};
        use wiremock::{Mock, MockServer, ResponseTemplate};
        let mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path_regex(".*/latency.txt$"))
            .respond_with(ResponseTemplate::new(200).set_body_string("OK"))
            .mount(&mock)
            .await;
        Mock::given(method("GET"))
            .and(path_regex(".*random.*"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_bytes(vec![0; 4096])
                    .set_delay(std::time::Duration::from_millis(75)),
            )
            .mount(&mock)
            .await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_string("OK")
                    .set_delay(std::time::Duration::from_millis(210)),
            )
            .mount(&mock)
            .await;
        let server = Server {
            id: "1".into(),
            url: format!("{}/upload.php", mock.uri()),
            name: "Local".into(),
            sponsor: "Test".into(),
            country: "CA".into(),
            lat: 0.0,
            lon: 0.0,
            distance: 0.0,
        };
        let config = crate::config::Config {
            output: crate::config::OutputConfig {
                quiet: true,
                format: Some(crate::config::Format::Compact),
                ..Default::default()
            },
            ..Default::default()
        };
        let storage = Arc::new(crate::storage::MockStorage::new());
        let orch = Orchestrator::from_config_with_storage(
            config,
            crate::orchestrator::EarlyExitFlags {
                generate_completion: None,
                dry_run: false,
                no_live_ui: false,
            },
            crate::orchestrator::StorageBuilder::new()
                .with_saver_arc(storage.clone())
                .with_history_arc(storage.clone()),
        )
        .unwrap();
        let client = orch.http_client().clone();
        let orch = orch.with_services(
            crate::services::ServiceContainer::new(client.clone())
                .with_server(LocalDiscovery {
                    server: server.clone(),
                    client,
                })
                .with_ip(LocalIp),
        );
        // Exercise the exact default runner used by main, including persistence/output.
        orch.run().await.unwrap();
        let saved = storage.load_recent(1).unwrap();
        assert_eq!(saved.len(), 1);
        assert!(saved[0].latency_download.is_some());
        assert!(saved[0].latency_upload.is_some());
        assert!(saved[0].overall_grade.is_some());
        assert!(saved[0].download.unwrap() > 0.0);
        assert!(saved[0].upload.unwrap() > 0.0);
        let json: serde_json::Value = serde_json::to_value(&saved[0]).unwrap();
        assert!(!json["latency_download"].is_null());
        // Verify phase timings survive into the formatter's input as well.
        let mut ctx = PhaseContext::new(orch.services_arc()).with_server(server);
        assert!(matches!(
            run_download(&orch, &mut ctx).await,
            PhaseOutcome::PhaseCompleted
        ));
        let dl = ctx.download_result().unwrap().clone();
        assert!(dl.duration_secs > 0.0);
        assert!(matches!(
            run_upload(&orch, &mut ctx).await,
            PhaseOutcome::PhaseCompleted
        ));
        let ul = ctx.upload_result().unwrap().clone();
        assert!(ul.duration_secs > 0.0);
        match crate::output_strategy::resolve_output_format(
            orch.config(),
            &dl,
            &ul,
            ctx.started.elapsed(),
        ) {
            crate::formatter::OutputFormat::Compact {
                dl_duration,
                ul_duration,
                elapsed,
                ..
            } => {
                assert!(dl_duration > 0.0 && ul_duration > 0.0);
                assert!(elapsed.as_secs_f64() >= dl_duration + ul_duration);
            }
            _ => panic!("expected compact formatter"),
        }
        assert!(matches!(
            run_result(&orch, &mut ctx).await,
            PhaseOutcome::PhaseCompleted
        ));
        assert!(ctx.elapsed().unwrap().as_secs_f64() >= dl.duration_secs);
    }

    fn make_test_services() -> std::sync::Arc<dyn Services> {
        let client = reqwest::Client::new();
        std::sync::Arc::new(crate::services::ServiceContainer::new(client))
    }

    #[test]
    fn test_phase_context_default() {
        let ctx = PhaseContext::new(make_test_services());
        assert!(ctx.client_ip().is_none());
        assert!(ctx.server().is_none());
    }

    #[test]
    fn test_phase_context_builder() {
        let ctx = PhaseContext::new(make_test_services()).with_client_ip("192.168.1.1");

        assert_eq!(ctx.client_ip(), Some("192.168.1.1"));
    }

    #[test]
    fn test_phase_executor_register() {
        let _executor = PhaseExecutor::new()
            .register(run_early_exit)
            .register(run_header);
    }

    fn make_ping_result() -> PingResult {
        PingResult {
            latency_ms: 12.5,
            jitter_ms: 1.3,
            packet_loss_pct: 0.0,
            samples: vec![11.0, 12.0, 14.0],
        }
    }

    #[test]
    fn test_ping_result_fields() {
        let r = make_ping_result();
        assert!((r.latency_ms - 12.5).abs() < f64::EPSILON);
        assert!((r.jitter_ms - 1.3).abs() < f64::EPSILON);
        assert!((r.packet_loss_pct - 0.0).abs() < f64::EPSILON);
        assert_eq!(r.samples, vec![11.0, 12.0, 14.0]);
    }

    #[test]
    fn test_phase_context_set_take_ping_result() {
        let mut ctx = PhaseContext::new(make_test_services());
        assert!(ctx.ping_result().is_none());

        ctx.set_ping_result(make_ping_result());
        assert!(ctx.ping_result().is_some());
        assert!((ctx.ping_result().unwrap().latency_ms - 12.5).abs() < f64::EPSILON);

        let taken = ctx.take_ping_result().unwrap();
        assert!((taken.latency_ms - 12.5).abs() < f64::EPSILON);
        assert!(ctx.ping_result().is_none());
    }

    #[test]
    fn test_phase_context_with_ping_result_builder() {
        let ctx = PhaseContext::new(make_test_services()).with_ping_result(make_ping_result());
        assert!((ctx.ping_result().unwrap().jitter_ms - 1.3).abs() < f64::EPSILON);
    }

    #[test]
    fn test_take_results_returns_ping() {
        let mut ctx = PhaseContext::new(make_test_services());
        ctx.set_ping_result(make_ping_result());

        let (ping, dl, ul) = ctx.take_results();
        assert!(ping.is_some());
        assert!((ping.unwrap().packet_loss_pct).abs() < f64::EPSILON);
        assert!(dl.is_none());
        assert!(ul.is_none());
        // Fields consumed — context is empty after take
        assert!(ctx.ping_result().is_none());
    }
}
