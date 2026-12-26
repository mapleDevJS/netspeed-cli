# Triage Labels

The skills speak in terms of five canonical triage roles. This file maps those roles to the actual label strings used in this repo's issue tracker.

| Label in mattpocock/skills | Label in our tracker | Meaning                                  |
| -------------------------- | -------------------- | ---------------------------------------- |
| `needs-triage`             | `needs-triage`       | Maintainer needs to evaluate this issue  |
| `needs-info`               | `needs-info`         | Waiting on reporter for more information |
| `ready-for-agent`          | `ready-for-agent`    | Fully specified, ready for an AFK agent  |
| `ready-for-human`          | `ready-for-human`    | Requires human implementation            |
| `wontfix`                  | `wontfix`            | Will not be actioned                     |

When a skill mentions a role (e.g. "apply the AFK-ready triage label"), use the corresponding label string from this table.

These labels record triage state only. `ready-for-agent` means fully specified, not scheduled or assigned: [#264](https://github.com/mapleDevJS/netspeed-cli/issues/264) decides what is next. They are used alongside the type, area and priority labels in [CONTRIBUTING.md](../../CONTRIBUTING.md#issues), not instead of them.

Edit the "Label in our tracker" column to match whatever vocabulary you actually use.
