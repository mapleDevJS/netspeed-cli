---
name: next-issue
description: 'Pick the first actionable issue from the #264 work queue and set up its branch. Pass "check" to only report.'
disable-model-invocation: true
argument-hint: "[check]"
---

# Next issue

Walk the **queue** in #264, select the first **actionable** issue, and leave a branch ready for `/implement`.

The rules live in `AGENTS.md` ("Choosing work from GitHub Issues", "Linking issues and resolving them"). Follow them; this skill is the procedure.

Two modes:

- **Take** (no argument): all steps. Typing `/next-issue` authorizes one GitHub write: creating the selected issue's linked branch.
- **Check** (`check`): steps 1–3, read-only.

## 1. Read the queue

```bash
git fetch origin
gh issue view 264 --json state,body,comments
```

List the entries of **Now**, then **Next**, in written order. One entry can name several issues ("#315, then #306"); expand it in that order. Keep each entry's prose: it often holds a condition, such as an owner-only step or a hold.

Done when every issue in both sections is on the list with its condition. If #264 is unavailable or its order is ambiguous, report that and stop.

## 2. Find the first actionable issue

Take the list in order. For each issue, gather the evidence:

```bash
gh issue view <n> --json number,title,state,body,comments,assignees
gh api "repos/{owner}/{repo}/issues/<n>/dependencies/blocked_by" --jq '.[] | "#\(.number) \(.state)"'
gh api --paginate "repos/{owner}/{repo}/issues/<n>/timeline" --jq '.[]
  | select(.event == "cross-referenced" and .source.issue.pull_request)
  | .source.issue | "PR #\(.number) \(.state) merged=\(.pull_request.merged_at)"'
gh issue develop --list <n>
```

**An open issue can already be finished.** PRs to `develop` use `Refs`, so their issue stays open until after a release. A merged PR doesn't prove completion either, since it may be one part of the work or only mention the issue. When a merged PR appears, read it and compare it with the issue's acceptance criteria. Judge blockers the same way: an open blocker is satisfied once its work is complete on `origin/develop`.

An issue is actionable when all of these hold:

- It is open, with acceptance criteria still unmet on `origin/develop`.
- Every blocker is satisfied, including those named only in the issue body or the queue prose.
- An agent can do the next step here: it needs no owner action, pending approval, or missing access or hardware.
- No open PR covers it, and no linked branch or other assignee shows someone already working on it.

Done at the first issue that meets all four, or when the list is exhausted. When the evidence for a condition is unclear, ask the maintainer about that issue before moving past it.

## 3. Report the selection

- **Selected**: number, title, and one line on why it is actionable.
- **Skipped**: every earlier issue, each with its reason and evidence (PR number, blocker, or quoted condition).
- **Recommended model** from the issue. If it says "Maintainer to confirm", say to keep the current model.
- **Needs**: anything the maintainer should have ready, such as a Windows machine or a second device on the network.

If nothing is actionable, give the skipped list and stop. In check mode, stop here.

## 4. Set up the branch

Run `git status --short` first. If there are uncommitted changes, stop and ask: they belong to other work.

Name the branch `<type>/<n>-<short-slug>`, with the type from the issue title (`ci/315-package-target-dir`).

```bash
gh issue develop <n> --base develop --name <branch> --checkout
```

If only part of the issue will be done, or linking fails, use `git switch --no-track -c <branch> origin/develop` and say the branch is not linked.

Done when `git branch --show-current` prints the new branch and `git rev-parse HEAD origin/develop` prints the same SHA twice.

## 5. Hand off

Run `just hooks-status` and report anything missing or stale. Then finish with the command for the maintainer to type, suggesting `/clear` first if this session holds unrelated work:

```text
/mattpocock-skills:implement #<n>
```

The skill ends here. Implementation starts when the maintainer types that command.
