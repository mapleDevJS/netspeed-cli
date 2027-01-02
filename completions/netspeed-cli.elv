
use builtin;
use str;

set edit:completion:arg-completer[netspeed-cli] = {|@words|
    fn spaces {|n|
        builtin:repeat $n ' ' | str:join ''
    }
    fn cand {|text desc|
        edit:complex-candidate $text &display=$text' '(spaces (- 14 (wcswidth $text)))$desc
    }
    var command = 'netspeed-cli'
    for word $words[1..-1] {
        if (str:has-prefix $word '-') {
            break
        }
        set command = $command';'$word
    }
    var completions = [
        &'netspeed-cli'= {
            cand --no-download 'Skip download test (bare switch enables; explicit true/false also accepted)'
            cand --no-upload 'Skip upload test (bare switch enables; explicit true/false also accepted)'
            cand --single 'Only use a single connection instead of multiple'
            cand --bytes 'Display values in bytes instead of bits'
            cand --simple 'Suppress verbose output, only show basic information'
            cand --csv 'Output in CSV format'
            cand --csv-delimiter 'Single character delimiter for CSV output [default: ,]'
            cand --csv-header 'Print CSV headers'
            cand --json 'Output in JSON format'
            cand --format 'Output format (supersedes --json, --csv, --simple)'
            cand --server 'Specify a server ID to test against (can be supplied multiple times)'
            cand --exclude 'Exclude a server from selection (can be supplied multiple times)'
            cand --source 'Source IP address to bind to (IPv4 or IPv6)'
            cand --timeout 'HTTP timeout in seconds [default: 10]'
            cand --generate-completion 'Generate shell completion script'
            cand --no-history 'Run without saving the result to history'
            cand --quiet 'Suppress all progress output (JSON/CSV still go to stdout)'
            cand --no-emoji 'Disable emoji output (for environments where emojis don''t render well)'
            cand --minimal 'Use ASCII/plain output; this is separate from --format minimal'
            cand --profile 'User profile for grading results (gamer, streamer, remote-worker, power-user, casual) [default: casual]'
            cand --theme 'Output color theme (dark, light, high-contrast, monochrome) [default: dark]'
            cand --strict-config 'Fail on invalid configuration (warnings remain nonfatal)'
            cand --ca-cert 'Path to a custom CA certificate file (PEM/DER format)'
            cand --tls-version 'Minimum TLS version to use (1.2 or 1.3)'
            cand --restrict-tls-domains 'Restrict TLS connections to speedtest.net and ookla.com domains'
            cand --pin-certs 'Restrict TLS connections to speedtest.net and ookla.com domains'
            cand --protocol 'Transport protocol for data transfer'
            cand --duration 'Run each measurement phase for a fixed duration (e.g., 10s, 30s, 60s)'
            cand --share 'Share the result: permalink or self-contained report (auto, local, url)'
            cand --share-endpoint 'Base URL of a result service for --share (also `share_endpoint` in config)'
            cand --share-out 'Where --share=local writes the report (file or directory)'
            cand --share-sign-key 'Ed25519 private key (PKCS#8 PEM) used to sign the shared result'
            cand --server-url 'Measure one explicit server instead of discovering speedtest.net servers'
            cand --probe-url 'Measure a self-hosted Netspeed Probe instead of speedtest.net'
            cand --unlimited-bytes 'Remove the byte cap entirely (no 256 MiB limit)'
            cand --list 'Display a list of speedtest.net servers sorted by distance'
            cand --history 'Display test history'
            cand --show-history-path 'Print the history file path and exit'
            cand --no-live-ui 'Disable live progress rendering in interactive terminals'
            cand --dry-run 'Validate configuration and exit without running tests'
            cand --show-config-path 'Show the configuration file path and exit'
            cand --methodology 'Print the measurement methodology version and document location, then exit'
            cand --share-anonymize 'Redact IP, ISP, location, server host and server distance from the shared result'
            cand --interactive 'Open a full-screen interactive session to run and cancel tests (R run, Esc cancel, ? help, Q quit)'
            cand -h 'Print help (see more with ''--help'')'
            cand --help 'Print help (see more with ''--help'')'
            cand -V 'Print version'
            cand --version 'Print version'
        }
    ]
    $completions[$command]
}
