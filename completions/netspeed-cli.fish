complete -c netspeed-cli -l no-download -d 'Skip download test (bare switch enables; explicit true/false also accepted)' -r -f -a "true\t''
false\t''"
complete -c netspeed-cli -l no-upload -d 'Skip upload test (bare switch enables; explicit true/false also accepted)' -r -f -a "true\t''
false\t''"
complete -c netspeed-cli -l single -d 'Only use a single connection instead of multiple' -r -f -a "true\t''
false\t''"
complete -c netspeed-cli -l bytes -d 'Display values in bytes instead of bits' -r -f -a "true\t''
false\t''"
complete -c netspeed-cli -l simple -d 'Suppress verbose output, only show basic information' -r -f -a "true\t''
false\t''"
complete -c netspeed-cli -l csv -d 'Output in CSV format' -r -f -a "true\t''
false\t''"
complete -c netspeed-cli -l csv-delimiter -d 'Single character delimiter for CSV output [default: ,]' -r
complete -c netspeed-cli -l csv-header -d 'Print CSV headers' -r -f -a "true\t''
false\t''"
complete -c netspeed-cli -l json -d 'Output in JSON format' -r -f -a "true\t''
false\t''"
complete -c netspeed-cli -l format -d 'Output format (supersedes --json, --csv, --simple)' -r -f -a "json\t'Machine-readable JSON output'
jsonl\t'JSON Lines for logging (one JSON object per line)'
csv\t'CSV format for spreadsheet analysis'
minimal\t'Ultra-minimal: just grade + speeds (e.g., "B+ 150.5↓ 25.3↑ 12ms")'
simple\t'Minimal one-line summary'
compact\t'Key metrics with quality ratings'
detailed\t'Full analysis with per-metric grades'
dashboard\t'Latency, download and upload cards with grades (default)'"
complete -c netspeed-cli -l server -d 'Specify a server ID to test against (can be supplied multiple times)' -r
complete -c netspeed-cli -l exclude -d 'Exclude a server from selection (can be supplied multiple times)' -r
complete -c netspeed-cli -l source -d 'Source IP address to bind to (IPv4 or IPv6)' -r
complete -c netspeed-cli -l timeout -d 'HTTP timeout in seconds [default: 10]' -r
complete -c netspeed-cli -l generate-completion -d 'Generate shell completion script' -r -f -a "bash\t''
zsh\t''
fish\t''
powershell\t''
elvish\t''"
complete -c netspeed-cli -l no-history -d 'Run without saving the result to history' -r -f -a "true\t''
false\t''"
complete -c netspeed-cli -l quiet -d 'Suppress all progress output (JSON/CSV still go to stdout)' -r -f -a "true\t''
false\t''"
complete -c netspeed-cli -l no-emoji -d 'Disable emoji output (for environments where emojis don\'t render well)' -r -f -a "true\t''
false\t''"
complete -c netspeed-cli -l minimal -d 'Use ASCII/plain output; this is separate from --format minimal' -r -f -a "true\t''
false\t''"
complete -c netspeed-cli -l profile -d 'User profile for grading results (gamer, streamer, remote-worker, power-user, casual) [default: casual]' -r
complete -c netspeed-cli -l theme -d 'Output color theme (dark, light, high-contrast, monochrome) [default: dark]' -r
complete -c netspeed-cli -l strict-config -d 'Fail on invalid configuration (warnings remain nonfatal)' -r -f -a "true\t''
false\t''"
complete -c netspeed-cli -l ca-cert -d 'Path to a custom CA certificate file (PEM/DER format)' -r
complete -c netspeed-cli -l tls-version -d 'Minimum TLS version to use (1.2 or 1.3)' -r
complete -c netspeed-cli -l restrict-tls-domains -l pin-certs -d 'Restrict TLS connections to speedtest.net and ookla.com domains' -r -f -a "true\t''
false\t''"
complete -c netspeed-cli -l protocol -d 'Transport protocol for data transfer' -r -f -a "http\t'Standard HTTP/HTTPS (default, compatible with all servers)'
raw\t'Raw TCP socket protocol on port 8080 (for gigabit+ testing)'
auto\t'Try raw first, fall back to HTTP with warning'"
complete -c netspeed-cli -l duration -d 'Run each measurement phase for a fixed duration (e.g., 10s, 30s, 60s)' -r
complete -c netspeed-cli -l share -d 'Share the result: permalink or self-contained report (auto, local, url)' -r -f -a "auto\t'Upload when an endpoint is configured; otherwise write a local report'
local\t'Always write a self-contained HTML report with a content hash'
url\t'Upload to the share endpoint and fail if that is not possible'"
complete -c netspeed-cli -l share-endpoint -d 'Base URL of a result service for --share (also `share_endpoint` in config)' -r -f
complete -c netspeed-cli -l share-out -d 'Where --share=local writes the report (file or directory)' -r -F
complete -c netspeed-cli -l share-sign-key -d 'Ed25519 private key (PKCS#8 PEM) used to sign the shared result' -r -F
complete -c netspeed-cli -l server-url -d 'Measure one explicit server instead of discovering speedtest.net servers' -r -f
complete -c netspeed-cli -l probe-url -d 'Measure a self-hosted Netspeed Probe instead of speedtest.net' -r -f
complete -c netspeed-cli -l unlimited-bytes -d 'Remove the byte cap entirely (no 256 MiB limit)' -r -f -a "true\t''
false\t''"
complete -c netspeed-cli -l list -d 'Display a list of speedtest.net servers sorted by distance'
complete -c netspeed-cli -l history -d 'Display test history'
complete -c netspeed-cli -l show-history-path -d 'Print the history file path and exit'
complete -c netspeed-cli -l no-live-ui -d 'Disable live progress rendering in interactive terminals'
complete -c netspeed-cli -l dry-run -d 'Validate configuration and exit without running tests'
complete -c netspeed-cli -l show-config-path -d 'Show the configuration file path and exit'
complete -c netspeed-cli -l methodology -d 'Print the measurement methodology version and document location, then exit'
complete -c netspeed-cli -l share-anonymize -d 'Redact IP, ISP, location, server host and server distance from the shared result'
complete -c netspeed-cli -l interactive -d 'Open a full-screen interactive session to run and cancel tests (R run, Esc cancel, ? help, Q quit)'
complete -c netspeed-cli -s h -l help -d 'Print help (see more with \'--help\')'
complete -c netspeed-cli -s V -l version -d 'Print version'
