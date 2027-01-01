# Accessibility

Netspeed CLI aims to make test results usable without animation, color, or a visual dashboard. This page describes available options, what has not been verified, and how to report a barrier.

## Use static, plain output

Start with a linear, labeled text report and turn off live progress:

```sh
netspeed-cli --minimal --no-live-ui
```

To also suppress color, prefix the command with `NO_COLOR=1` in a POSIX shell. In PowerShell, set `$env:NO_COLOR = '1'` before running the command if you want that setting for the current terminal session. For other output formats, `--no-emoji` removes emoji indicators; setting `PREFER_REDUCED_MOTION=1` disables live refreshes in favor of static output. See the [README](../README.md) for CLI options and supported operating systems.

## The default report

The card report says in words or arrows everything that its colors show: download and upload have `↓`
and `↑` with a label, grades are letters, and a card without a value says `skipped`, `failed` or
`unavailable`. It uses box-drawing characters and bar charts, which a screen reader may read out one by
one; `--minimal` avoids them.

## What has not been verified

Plain output is an alternative to the live dashboard, not a guarantee of screen-reader compatibility. Native screen-reader support, including VoiceOver, has not been confirmed. See the [native terminal acceptance checklist](terminal-ui-native-acceptance.md) for tested and outstanding scenarios.

## Report a barrier

Open the [Bug Report form](https://github.com/mapleDevJS/netspeed-cli/issues/new?template=bug_report.yml). If the form itself is a barrier, use a [blank issue](https://github.com/mapleDevJS/netspeed-cli/issues/new?template=blank) and put “Accessibility” in the title. Text is enough; no recording or screenshot is required.

If you can, include the CLI version, operating system, terminal, assistive technology (if relevant), the step that failed, and what you expected to happen. Remove private details from any output you share.

For contributors: when changing terminal output, verify that the static report still presents the measurements in labeled text without relying on color or animation. Update the acceptance checklist when new native evidence is available.
