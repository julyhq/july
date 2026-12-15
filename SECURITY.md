# Security policy

## Supported versions

July has no releases yet. Until it does, security fixes go to `master`. After the first release, only the latest release receives security fixes, so please check that the issue still happens on it before reporting.

Issues in Jan itself that also affect July are welcome here too. Jan is a separate project; please report to its maintainers as well.

## Reporting a vulnerability

**Please don't open a public issue, discussion or pull request for a security vulnerability.**

Report it privately through [GitHub's private vulnerability reporting](https://github.com/julyhq/july/security/advisories/new) (the **Report a vulnerability** button on the [Security tab](https://github.com/julyhq/july/security)). The report, the discussion and the fix stay in one private place, and we can request a CVE and credit you when the advisory is published.

Please include:

- the affected version or commit, and your platform
- steps to reproduce, or a proof of concept
- the impact as you understand it

## What to expect

July is maintained by volunteers, so these are aims, not guarantees:

- We acknowledge your report within 7 days.
- We tell you whether we can reproduce it, and give you an idea of when a fix might land.
- We tell you when it's fixed, and credit you in the advisory unless you'd rather stay anonymous.

Please give us reasonable time to fix the issue before disclosing it publicly. If we haven't responded within 30 days, feel free to remind us in a comment on the advisory.

## Scope

In scope: the July desktop app, its `july` CLI, the local API server, the bundled llama.cpp engine integration, the extensions and plugins in this repository, the updater and our CI workflows.

Out of scope: vulnerabilities in models themselves (such as jailbreaks or prompt injection that doesn't cross a security boundary), in third-party model providers, and in llama.cpp, Tauri or other upstream projects. Please report those upstream, though we'd like to hear about them if July needs to change because of them.
