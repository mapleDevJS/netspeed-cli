// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
use clap::Parser;
use netspeed_cli::bin_errors::{
    exit_codes, is_config_error, is_list_sentinel, is_network_error, machine_error_format,
    print_config_messages, print_error,
};
use netspeed_cli::cli::{Args, OutputFormatType};
use netspeed_cli::config::{ConfigFile, resolve};
use netspeed_cli::orchestrator::Orchestrator;

fn main() {
    let args = match Args::try_parse() {
        Ok(a) => a,
        Err(e) => {
            let _ = e.print();
            let code = if e.use_stderr() {
                exit_codes::USAGE_ERROR
            } else {
                exit_codes::SUCCESS
            };
            std::process::exit(code);
        }
    };

    if args.show_history_path {
        if let Some(path) = netspeed_cli::history::get_history_path() {
            println!("{}", path.display());
            return;
        }
        eprintln!("No history path available.");
        std::process::exit(exit_codes::CONFIG_ERROR);
    }

    if args.methodology {
        println!("{}", netspeed_cli::methodology::describe());
        return;
    }

    let config = match resolve(&args, &ConfigFile::Standard) {
        Ok(resolved) => {
            print_config_messages(&resolved.report);
            resolved.config
        }
        Err(rejected) => {
            print_config_messages(&rejected.report);
            let machine_fmt = machine_error_format(&rejected.config);
            print_error(
                &rejected.error,
                exit_codes::CONFIG_ERROR,
                machine_fmt,
                false,
            );
            std::process::exit(exit_codes::CONFIG_ERROR);
        }
    };
    let machine_fmt = machine_error_format(&config);

    if config.output.no_emoji {
        // SAFETY: called before any threads are spawned; set_var is UB only under data races.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("NO_EMOJI", "1");
        }
    }

    let orchestrator = match Orchestrator::from_resolved(&args, config) {
        Ok(o) => o,
        Err(e) => {
            print_error(&e, exit_codes::CONFIG_ERROR, machine_fmt, false);
            std::process::exit(exit_codes::CONFIG_ERROR);
        }
    };

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("Failed to create Tokio runtime");

    let probe_mode = orchestrator.config().probe_url().is_some();
    let exit_code = rt.block_on(run_speedtest(orchestrator, machine_fmt, probe_mode));
    std::process::exit(exit_code);
}

async fn run_speedtest(
    orchestrator: Orchestrator,
    machine_error_format: Option<OutputFormatType>,
    probe_mode: bool,
) -> i32 {
    let run = orchestrator.run();
    let interrupt = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            eprintln!("Could not register Ctrl+C handler: {error}");
            std::future::pending::<()>().await;
        }
    };

    let result = match netspeed_cli::interrupt::run_or_interrupt(run, interrupt).await {
        Ok(result) => result,
        Err(netspeed_cli::interrupt::Interrupted) => {
            let _ = std::io::Write::write_all(&mut std::io::stderr().lock(), b"\nInterrupted.\n");
            let _ = std::io::Write::flush(&mut std::io::stderr().lock());
            return exit_codes::INTERRUPTED;
        }
    };

    match result {
        Ok(()) => exit_codes::SUCCESS,
        Err(ref e) if is_list_sentinel(e) => exit_codes::SUCCESS,
        Err(ref e) if is_network_error(e) => {
            print_error(
                e,
                exit_codes::NETWORK_ERROR,
                machine_error_format,
                probe_mode,
            );
            exit_codes::NETWORK_ERROR
        }
        Err(ref e) if is_config_error(e) => {
            print_error(
                e,
                exit_codes::CONFIG_ERROR,
                machine_error_format,
                probe_mode,
            );
            exit_codes::CONFIG_ERROR
        }
        Err(e) => {
            print_error(
                &e,
                exit_codes::INTERNAL_ERROR,
                machine_error_format,
                probe_mode,
            );
            exit_codes::INTERNAL_ERROR
        }
    }
}
