# Netspeed CLI

Netspeed CLI measures network speed from the command line, either against speedtest.net or
against a self-hosted Probe. This glossary fixes the terms used for the people who try it and
for the ways it presents a test.

## Language

### People

**Probe tester**:
Someone other than the maintainer who runs both the Probe and the client on machines they
control, without live help.
_Avoid_: Outside tester, pilot user

**CLI tester**:
Someone new to Netspeed CLI who follows the README and runs one speed test, without live help.
_Avoid_: Outside tester, cold tester

### Presentation

**One-shot run**:
A single test that prints a Report and exits. This is what the plain command does.
_Avoid_: CLI mode, headless mode

**Interactive session**:
A full-screen session, opened on request, in which the user starts tests and browses past results.
_Avoid_: TUI, dashboard, monitor

**Live display**:
The temporary progress view shown during a One-shot run and removed when the test ends.
_Avoid_: Dashboard, live dashboard, live UI

**Report**:
The final human-readable result of a One-shot run, which stays in the terminal.
_Avoid_: Dashboard (it names one output format), summary screen
