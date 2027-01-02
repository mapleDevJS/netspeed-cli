# Configuration Migration Guide

This document helps users migrate their `config.toml` when netspeed-cli introduces breaking changes.

## v0.19.0 → Unreleased

A config file that is there but cannot be read now stops the run with exit code 65, strict or not,
because it may contain TLS settings (#363). This covers a file without read permission, a folder in its
place, a broken symbolic link, and a config folder without access. If a run now stops, fix the access or
remove the file. `--show-config-path` prints where it is. A missing file is still not a problem.

On macOS, and on Linux unless `XDG_CONFIG_HOME` points elsewhere, a home folder without access also stops
the run, because a config file could be in it. This can happen when a service or `sudo -u` keeps another
user's `HOME`. Set `HOME` to a folder that the user can open.

In Rust code, `config::resolve` returns a `Rejected` for such a file.

If you use the unsupported modules `download` or `transport` directly, `download::DownloadConfig` and
`transport::TransferConfig` have a new field, `stall_timeout` (#399). It limits how long an HTTP download
waits for data. The total timeout of the `reqwest::Client` you pass no longer applies to download
requests, so set `stall_timeout` if you need a limit other than 10 seconds:

```rust
let config = DownloadConfig {
    stall_timeout: Duration::from_secs(60),
    ..DownloadConfig::default()
};
```

Plain `netspeed-cli` now prints the card report (the `dashboard` format) instead of the `detailed`
report (#320). To keep the previous report, set `format = "detailed"` or pass `--format detailed`.

In Rust code, the unsupported module `history` no longer has `get_averages` and `format_comparison`.
There is no public replacement; compute the average from `history::load`.

`cli::Args` has a new field, `interactive: bool` (`--interactive`, #325). Code that builds an `Args`
with `..Args::default()` is unaffected; a struct literal that lists every field needs `interactive:
false` added.

With no profile set, grades now use `casual` (relaxed thresholds for everyday use) instead of
`power-user` (#323). An unknown `--profile` value still falls back to the new default, and the
warning names it; an unknown `profile` in the config file is still a validation error, unchanged.
To keep the previous grades, set `profile = "power-user"` or pass
`--profile power-user`. This does not change any profile's own thresholds or weights, and JSON, JSONL
and CSV keep the same fields — only the grades a default run produces change.

## v0.18.x → v0.19.0

### Settings that now take effect

Some keys were documented but ignored. Check your `config.toml` for values you had forgotten:

| Key | Before | Now |
|-----|--------|-----|
| `protocol` | Ignored | Applied. With `raw` or `auto`, `--source` and `--probe-url` need an explicit `--protocol http` |
| `format`, `quiet`, `no_emoji` | Ignored | Applied. Override with `--format detailed`, `--quiet=false` or `--no-emoji=false` |

An explicit flag now beats the same setting in the file. Before, `--timeout 10`, `--theme dark` and
`--csv-delimiter ,` lost to the file because they equal the defaults. Different settings can still
interact: `duration` in the file wins over `--unlimited-bytes`, and `--minimal` changes the report
only in the `detailed` format.

### Problems in the file

- An invalid value no longer discards the whole file. Only that key is ignored, with a message.
- An invalid `tls_version` or `pin_certs` now always stops the run, in strict mode or not. So does a file
  that cannot be parsed if it mentions either key outside a comment line. A file that cannot be read
  does not stop a normal run, which then continues without its settings, TLS ones included (#363).
- `strict = true` and `--strict-config` now also fail on an invalid `protocol`, `format`,
  `duration`, `timeout` or `tls_version`, and on any value of the wrong type. `--strict-config`
  also fails when the file cannot be parsed, or when opening it fails. A broken symbolic link or a
  config folder without access still counts as "no file" (#363).
- Unknown keys and the deprecated `json`, `csv` and `simple` keys now print a warning. The
  deprecated keys still work, but `format` wins over them. Use `format = "json"` instead.

### Rust code

[`api`](https://docs.rs/netspeed-cli/latest/netspeed_cli/api/) is unchanged and no longer reads the
user's config file. If you use the unsupported modules directly, `config::resolve` is now the only
function that builds a configuration from flags and a file:

```rust
// Before
let config = Config::from_args(&args);
// Now. `ConfigFile::At(path)` reads another file and `ConfigFile::Ignored` reads none.
let resolved = resolve(&args, &ConfigFile::Standard).map_err(|rejected| rejected.error)?;
let config = resolved.config; // `resolved.report` holds the messages to show
```

On failure, `resolve` returns a `Rejected`, which holds the `error` and the messages.

| Item | Change |
|------|--------|
| `cli::Args` fields `timeout`, `theme`, `csv_delimiter`, `protocol`, `no_emoji` | Now `Option`; wrap the value in `Some`, or use `None` for "not given" |
| `config::ConfigSource`, `OutputSource`, `TestSource`, `NetworkSource`, `ServerSource`, `ShareSource`, and the module `config::source` | Removed. Set the fields of `cli::Args` and call `config::resolve`. A `config::Config` filled in by hand still works for `http::Settings` and output, but skips validation |
| `config::Config::from_args`, `from_args_with_file`, `from_source`, `validate_and_report` | Removed. Use `config::resolve`, which also validates |
| `config::load_config_file`, `config::validate_config` | Removed. `config::resolve` reads and validates the file |
| `orchestrator::Orchestrator::new` | Removed. Pass the `Config` from `config::resolve` to `Orchestrator::from_resolved` and print the messages yourself |
| `config::File` | New fields `format`, `quiet`, `no_emoji` |
| `config::OutputConfig` | New field `no_emoji` |
| `bin_errors::machine_error_format` | Takes the resolved `Config` instead of `Args`. Get one from the new `config::resolve` |
| `bin_errors::print_error`, `print_machine_error`, `render_machine_error`, `suggestion_for_error` | New last argument `probe_mode: bool`. Pass `true` for a `--probe-url` run, otherwise `false` |
| `config::get_config_path_internal`, `http::create_client` | No longer print warnings. Get the messages from `config::resolve` |
| `orchestrator::Orchestrator::from_resolved` | New. Expects a `Config` that `config::resolve` accepted; it does not repeat the option rules. It ignores `Args::history` and `Args::show_config_path`, which the binary now handles itself, and runs a test. Call `history::show` or `config::get_config_path_internal` instead |
| `formatter::format_verbose_sections`, and the modules `formatter::estimates` and `formatter::stability` with their re-exports `format_targets`, `show`, `compute_cv`, `compute_percentiles`, `format_stability_line` | Removed. No command showed this output. For a coefficient of variation, read `download_cv` and `upload_cv` in `TestResult` |
| `profiles::UsageTarget`, `profiles::profile_usage_targets` | Removed. Only the code above used them |
| `profiles::UserProfile::show_*` (`show_latency_details`, `show_bufferbloat`, `show_stability`, `show_percentiles`, `show_usage_check`, `show_estimates`, `show_history`, `show_ul_dl_ratio`, `show_peaks`, `show_latency_under_load`) | Removed. Every profile shows the same sections |

## v0.8.0 → v0.9.0

### Deprecated Options

The following options are deprecated. They still work, but use the replacement:

| Old Option | Replacement |
|------------|-------------|
| `simple = true` | `format = "simple"` or `format = "compact"` |
| `csv = true` | `format = "csv"` |
| `json = true` | `format = "json"` |

### New Options

The following new options are available in v0.9.0:

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `strict` | boolean | `false` | Enable strict config mode - show warnings for invalid values |
| `profile` | string | `power-user` | User profile: `gamer`, `streamer`, `remote-worker`, `power-user`, `casual` |
| `theme` | string | `dark` | Output theme: `dark`, `light`, `high-contrast`, `monochrome` |
| `custom_user_agent` | string | (browser UA) | Custom HTTP user agent string |

### Example Migration

**Before (v0.7.x):**
```toml
no_download = false
no_upload = false
simple = false
csv = false
json = false
timeout = 10
```

**After (v0.9.0):**
```toml
no_download = false
no_upload = false
timeout = 10

# New in v0.9.0
profile = \"power-user\"
theme = \"dark\"
```

### Format Changes

The `--format` flag now supersedes individual `--json`, `--csv`, and `--simple` flags:

| Old Flag | New Flag |
|----------|----------|
| `--json` | `--format json` |
| `--csv` | `--format csv` |
| `--simple` | `--format simple` |

The old flags are still accepted but deprecated and will be removed in a future version.

## v0.7.0 → v0.8.0

No breaking config changes in this release.

## General Configuration

### Config File Location

Run `netspeed-cli --show-config-path` to print it. It depends on the platform.

### Configuration Precedence

A CLI argument overrides the same setting in the config file, which overrides the built-in default:

```
CLI args (highest priority)
    ↓
Config file
    ↓
Built-in defaults (lowest priority)
```

### Validation

Run `--dry-run` to validate your configuration without executing a test:

```bash
netspeed-cli --dry-run
```

This will show which server would be selected and confirm connectivity.
