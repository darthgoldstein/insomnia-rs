# AI usage

This project was written by an AI coding agent (Claude, via Claude Code) under human direction. This page says what
that covered and what it did not.

## Who did what

| Work                                                                   | Who                                                                    |
| ---------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| Most application code, tests, and documentation drafts                 | AI agent                                                               |
| Choosing what to build next, and reviewing the results                 | Human maintainer                                                       |
| Running the commands that touch real accounts (signing, store uploads) | Human maintainer (not yet done; the agent cannot reach those services) |
| Security review                                                        | Not done. There has been no independent audit.                         |

## Resource figures

The figures the repository can give are filled in from `scripts/ai-usage.sh`, which counts commits by the agent's
address and the days they span. The rest must come from the usage dashboard or the session logs, not from memory, so
they stay blank until the maintainer collects them.

| Item                                    | Value                                                  |
| --------------------------------------- | ------------------------------------------------------ |
| Agent sessions                          | TBD                                                    |
| Models used (exact IDs and dates)       | TBD                                                    |
| Input, output and cached tokens         | TBD                                                    |
| Estimated cost (USD, list price, dated) | TBD                                                    |
| Wall-clock time                         | TBD (commits span 2026-12-16 to 2026-12-25, on 9 days) |
| Agent-driven commits                    | 171 of 173 (2026-12-25)                                |
| Human review hours                      | TBD                                                    |

Before each release, run `scripts/ai-usage.sh`, collect the rest from the dashboard, update this table and mirror the
summary in `CONTRIBUTING.md`, the About dialog and the release notes.
