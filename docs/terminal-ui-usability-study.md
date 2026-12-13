# Terminal UI usability study protocol

This is a small formative study for comprehension and task completion. It does
not establish population-wide usability or replace native platform and
accessibility acceptance. Do not report a participant score until sessions are
completed and results are summarized.

## Participants and setup

- Recruit 10 adult CLI users: two each for the gamer, streamer, remote-worker,
  power-user, and casual profiles. Include a mix of occasional and frequent CLI
  users. Profile labels are test scenarios, not claims about participants.
- Obtain informed consent before recording. Prefer observer notes; record screen
  or audio only with explicit consent. Do not collect names, public IP addresses,
  server identifiers, or actual speed-test history.
- Use a disposable checkout and deterministic local fixture results. Do not send
  participant traffic to speedtest.net. Use the same fixture set and terminal
  dimensions for each participant; record OS, terminal, dimensions, font, theme,
  and CLI familiarity.
- Run sessions individually. Give each task verbatim, do not coach during the
  task, and record completion, time, errors, assistance, and the participant's
  own interpretation.

## Tasks

1. Start a test and say which phase is running and what the live rate represents.
2. After completion, identify download, upload, and overall quality from the
   final report.
3. Explain which observed result matters most for the assigned profile and why.
4. Review a fixture with upload skipped and explain whether upload was measured.
5. Review a degraded or incomplete fixture and identify what is known and what
   remains unavailable.
6. Find the documented way to disable live rendering and describe when they
   would use it.

Use a consistent fixture for each task across participants. Include a successful
run, a skipped phase, and a degraded/partial result. Do not score interpretations
that require measurements absent from the fixture.

## Scoring and decision

Record each task as unassisted success, success after help, or failure. Also ask
participants to rate clarity from 1 (unclear) to 5 (very clear) after each task.
The usability category can be scored 9+ only if at least 90% of all task attempts
are unassisted successes, at least 9 of 10 participants correctly distinguish a
skipped measurement from a measured zero, median clarity is at least 4.5/5, and
there are no unresolved critical or high-severity issues. Otherwise, record the
observed result, fix the highest-severity issue, and repeat the affected tasks.

This sample is formative and too small for population-level claims. Preserve
only de-identified task counts and issue summaries; delete identifiable
recordings after notes have been checked. Do not publish participant quotations
or recordings without separate consent.
