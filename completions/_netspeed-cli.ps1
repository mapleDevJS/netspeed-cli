
using namespace System.Management.Automation
using namespace System.Management.Automation.Language

Register-ArgumentCompleter -Native -CommandName 'netspeed-cli' -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)

    $commandElements = $commandAst.CommandElements
    $command = @(
        'netspeed-cli'
        for ($i = 1; $i -lt $commandElements.Count; $i++) {
            $element = $commandElements[$i]
            if ($element -isnot [StringConstantExpressionAst] -or
                $element.StringConstantType -ne [StringConstantType]::BareWord -or
                $element.Value.StartsWith('-') -or
                $element.Value -eq $wordToComplete) {
                break
        }
        $element.Value
    }) -join ';'

    $completions = @(switch ($command) {
        'netspeed-cli' {
            [CompletionResult]::new('--no-download', '--no-download', [CompletionResultType]::ParameterName, 'Skip download test (bare switch enables; explicit true/false also accepted)')
            [CompletionResult]::new('--no-upload', '--no-upload', [CompletionResultType]::ParameterName, 'Skip upload test (bare switch enables; explicit true/false also accepted)')
            [CompletionResult]::new('--single', '--single', [CompletionResultType]::ParameterName, 'Only use a single connection instead of multiple')
            [CompletionResult]::new('--bytes', '--bytes', [CompletionResultType]::ParameterName, 'Display values in bytes instead of bits')
            [CompletionResult]::new('--simple', '--simple', [CompletionResultType]::ParameterName, 'Suppress verbose output, only show basic information')
            [CompletionResult]::new('--csv', '--csv', [CompletionResultType]::ParameterName, 'Output in CSV format')
            [CompletionResult]::new('--csv-delimiter', '--csv-delimiter', [CompletionResultType]::ParameterName, 'Single character delimiter for CSV output [default: ,]')
            [CompletionResult]::new('--csv-header', '--csv-header', [CompletionResultType]::ParameterName, 'Print CSV headers')
            [CompletionResult]::new('--json', '--json', [CompletionResultType]::ParameterName, 'Output in JSON format')
            [CompletionResult]::new('--format', '--format', [CompletionResultType]::ParameterName, 'Output format (supersedes --json, --csv, --simple)')
            [CompletionResult]::new('--server', '--server', [CompletionResultType]::ParameterName, 'Specify a server ID to test against (can be supplied multiple times)')
            [CompletionResult]::new('--exclude', '--exclude', [CompletionResultType]::ParameterName, 'Exclude a server from selection (can be supplied multiple times)')
            [CompletionResult]::new('--source', '--source', [CompletionResultType]::ParameterName, 'Source IP address to bind to (IPv4 or IPv6)')
            [CompletionResult]::new('--timeout', '--timeout', [CompletionResultType]::ParameterName, 'HTTP timeout in seconds [default: 10]')
            [CompletionResult]::new('--generate-completion', '--generate-completion', [CompletionResultType]::ParameterName, 'Generate shell completion script')
            [CompletionResult]::new('--no-history', '--no-history', [CompletionResultType]::ParameterName, 'Run without saving the result to history')
            [CompletionResult]::new('--quiet', '--quiet', [CompletionResultType]::ParameterName, 'Suppress all progress output (JSON/CSV still go to stdout)')
            [CompletionResult]::new('--no-emoji', '--no-emoji', [CompletionResultType]::ParameterName, 'Disable emoji output (for environments where emojis don''t render well)')
            [CompletionResult]::new('--minimal', '--minimal', [CompletionResultType]::ParameterName, 'Use ASCII/plain output; this is separate from --format minimal')
            [CompletionResult]::new('--profile', '--profile', [CompletionResultType]::ParameterName, 'User profile for grading results (gamer, streamer, remote-worker, power-user, casual) [default: casual]')
            [CompletionResult]::new('--theme', '--theme', [CompletionResultType]::ParameterName, 'Output color theme (dark, light, high-contrast, monochrome) [default: dark]')
            [CompletionResult]::new('--strict-config', '--strict-config', [CompletionResultType]::ParameterName, 'Fail on invalid configuration (warnings remain nonfatal)')
            [CompletionResult]::new('--ca-cert', '--ca-cert', [CompletionResultType]::ParameterName, 'Path to a custom CA certificate file (PEM/DER format)')
            [CompletionResult]::new('--tls-version', '--tls-version', [CompletionResultType]::ParameterName, 'Minimum TLS version to use (1.2 or 1.3)')
            [CompletionResult]::new('--restrict-tls-domains', '--restrict-tls-domains', [CompletionResultType]::ParameterName, 'Restrict TLS connections to speedtest.net and ookla.com domains')
            [CompletionResult]::new('--pin-certs', '--pin-certs', [CompletionResultType]::ParameterName, 'Restrict TLS connections to speedtest.net and ookla.com domains')
            [CompletionResult]::new('--protocol', '--protocol', [CompletionResultType]::ParameterName, 'Transport protocol for data transfer')
            [CompletionResult]::new('--duration', '--duration', [CompletionResultType]::ParameterName, 'Run each measurement phase for a fixed duration (e.g., 10s, 30s, 60s)')
            [CompletionResult]::new('--share', '--share', [CompletionResultType]::ParameterName, 'Share the result: permalink or self-contained report (auto, local, url)')
            [CompletionResult]::new('--share-endpoint', '--share-endpoint', [CompletionResultType]::ParameterName, 'Base URL of a result service for --share (also `share_endpoint` in config)')
            [CompletionResult]::new('--share-out', '--share-out', [CompletionResultType]::ParameterName, 'Where --share=local writes the report (file or directory)')
            [CompletionResult]::new('--share-sign-key', '--share-sign-key', [CompletionResultType]::ParameterName, 'Ed25519 private key (PKCS#8 PEM) used to sign the shared result')
            [CompletionResult]::new('--server-url', '--server-url', [CompletionResultType]::ParameterName, 'Measure one explicit server instead of discovering speedtest.net servers')
            [CompletionResult]::new('--probe-url', '--probe-url', [CompletionResultType]::ParameterName, 'Measure a self-hosted Netspeed Probe instead of speedtest.net')
            [CompletionResult]::new('--unlimited-bytes', '--unlimited-bytes', [CompletionResultType]::ParameterName, 'Remove the byte cap entirely (no 256 MiB limit)')
            [CompletionResult]::new('--list', '--list', [CompletionResultType]::ParameterName, 'Display a list of speedtest.net servers sorted by distance')
            [CompletionResult]::new('--history', '--history', [CompletionResultType]::ParameterName, 'Display test history')
            [CompletionResult]::new('--show-history-path', '--show-history-path', [CompletionResultType]::ParameterName, 'Print the history file path and exit')
            [CompletionResult]::new('--no-live-ui', '--no-live-ui', [CompletionResultType]::ParameterName, 'Disable live progress rendering in interactive terminals')
            [CompletionResult]::new('--dry-run', '--dry-run', [CompletionResultType]::ParameterName, 'Validate configuration and exit without running tests')
            [CompletionResult]::new('--show-config-path', '--show-config-path', [CompletionResultType]::ParameterName, 'Show the configuration file path and exit')
            [CompletionResult]::new('--methodology', '--methodology', [CompletionResultType]::ParameterName, 'Print the measurement methodology version and document location, then exit')
            [CompletionResult]::new('--share-anonymize', '--share-anonymize', [CompletionResultType]::ParameterName, 'Redact IP, ISP, location, server host and server distance from the shared result')
            [CompletionResult]::new('--interactive', '--interactive', [CompletionResultType]::ParameterName, 'Open a full-screen interactive session to run and cancel tests (R run, Esc cancel, ? help, Q quit)')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help (see more with ''--help'')')
            [CompletionResult]::new('-V', '-V ', [CompletionResultType]::ParameterName, 'Print version')
            [CompletionResult]::new('--version', '--version', [CompletionResultType]::ParameterName, 'Print version')
            break
        }
    })

    $completions.Where{ $_.CompletionText -like "$wordToComplete*" } |
        Sort-Object -Property ListItemText
}
