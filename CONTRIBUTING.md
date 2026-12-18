# Contributing to Krad ADE

Bug reports, proposals and pull requests are welcome. This page explains how issues are handled
and what to do before opening a pull request.

## Where to go

| You have | Go to |
|---|---|
| A bug you can describe | [Bug report](https://github.com/joordih/krad-ade/issues/new?template=bug_report.yml) |
| A concrete improvement | [Feature request](https://github.com/joordih/krad-ade/issues/new?template=feature_request.yml) |
| A question or a setup problem | [Q&A](https://github.com/joordih/krad-ade/discussions/categories/q-a) |
| An idea still taking shape | [Ideas](https://github.com/joordih/krad-ade/discussions/categories/ideas) |
| A security vulnerability | The [security policy](SECURITY.md), never a public issue |

## Opening an issue

- Search the open and closed issues first. If yours is already there, add what you know to it, or
  a 👍 if you have nothing new to add.
- Keep each issue to one bug or one proposal.
- Try the [latest release](https://github.com/joordih/krad-ade/releases/latest) before reporting a
  bug.
- Remove tokens, keys, private code and personal data from logs and screenshots.
- You may write an issue with the help of AI, but reproduce the bug yourself and check that every
  detail is true before you post it.
- Write in English if you can, so that more people can help.

## What happens next

1. New issues start as `needs-triage` until a maintainer reads them.
2. If something is missing, the issue becomes `needs-info` and a maintainer asks for it. After 14
   days without an answer it may be closed. Reply with the details and it will be reopened.
3. A bug that has been reproduced, or a proposal that has been accepted, becomes `confirmed` and is
   open for anyone to work on.
4. The issue closes when its pull request is merged. If it closes for any other reason, such as a
   duplicate or a proposal that does not fit the project, a maintainer explains why.

Issues are handled as time allows, with no promised response times. Please don't ask for updates
unless you have something new to add.

## Labels

Maintainers apply these labels, alongside the type of issue (`bug`, `enhancement`,
`documentation`):

| Group | Labels |
|---|---|
| State | `needs-triage`, `needs-info`, `confirmed` |
| Priority | `priority: critical`, `priority: high`, `priority: low`; no label means normal |
| Platform | `os: windows`, `os: macos`, `os: linux` |
| Area | `area: chat`, `area: terminal`, `area: ui`, `area: agents`, `area: remote`, `area: git`, `area: updates` |

`priority: critical` is for data loss, security problems, and crashes that stop the app from being
used.

Looking for somewhere to start? Try
[`good first issue`](https://github.com/joordih/krad-ade/labels/good%20first%20issue) or
[`help wanted`](https://github.com/joordih/krad-ade/labels/help%20wanted).

## Pull requests

- **Small fixes** can go straight to a pull request.
- **Large changes**, such as a new feature, a new dependency or a change to the crate structure,
  need an issue first, so the approach is agreed before you spend time on it.
- Comment on an issue before you start on it, so that two people don't do the same work.
- Link the issue in the description with `Fixes #123`.
- Follow [`CLAUDE.md`](CLAUDE.md), the engineering guide for every change, and run its checks:

```bash
just format-check        # rustfmt with the pinned nightly
just lint                # clippy, pedantic, no unwrap / expect / panic
cargo test --workspace
```

Contributions are dual licensed as described in the [README](README.md#license).
