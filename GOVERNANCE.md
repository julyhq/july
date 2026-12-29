# Governance

July is run by its maintainers, in the open, on GitHub. This document says who decides what and how, so that the project keeps working when people come and go.

## Roles

- **Contributors**: anyone who opens an issue or pull request.
- **Maintainers**: members of the [`maintainers`](https://github.com/orgs/julyhq/teams/maintainers) team. They review and merge pull requests, triage issues and alerts, and approve releases. Maintainer rights are granted through the team only, never to individuals directly.
- **Owners**: owners of the `julyhq` organization. They manage org settings, membership and secrets. Every owner is also a maintainer.
- **Signers**: maintainers who can sign with an Apple Developer account or a Windows code-signing certificate, either their own or one its holder has authorized them to sign with, and are willing to sign releases. See [Releases](#releases).

We aim for at least three maintainers and three owners, from more than one employer where possible, so that no single person or company can stall the project.

## Decisions

- **Day to day**, a pull request is merged once it has passing checks and an approving review from a maintainer other than its author.
- **Larger changes** (new features that affect privacy or security, dropping a platform, new dependencies with network access, changes to this document) are discussed in an issue first. They go ahead when maintainers agree, or when no maintainer objects within 7 days.
- **When maintainers disagree**, they try to reach consensus in the issue. If that fails, maintainers vote; a simple majority of active maintainers decides.
- **Security reports** are handled privately by maintainers. See [SECURITY.md](SECURITY.md).

## Adding and removing maintainers

- **Adding**: any maintainer can nominate a contributor with a track record of good reviews or contributions, in a maintainers-only discussion or a public issue. They join if a majority of active maintainers agree and none objects within 7 days.
- **Stepping down**: a maintainer can leave at any time by saying so. Please hand over anything only you hold (a signing role, an open release) first.
- **Inactivity**: a maintainer with no activity on the project (reviews, commits, issue comments) for more than 60 days is asked whether they want to stay. If they don't answer within 14 days, they move to emeritus status and leave the team. They can come back by asking.
- **Removal for cause**: a maintainer who breaks the project's policies or abuses their access can be removed by a two-thirds majority of the other active maintainers. Access is revoked immediately in urgent cases (for example a compromised account), with the vote afterwards.

When someone leaves, owners remove their access the same day and check whether any secret they could read needs to be rotated.

## Rules on `master`

- Changes go through pull requests. Only squash merges.
- At least one approving review from someone other than the author.
- Required checks: Rust Check and Linter & Test.
- No force pushes and no deletion.
- [`CODEOWNERS`](.github/CODEOWNERS) assigns every file to the maintainers team.

## Releases

- **Releases are drafts first.** CI builds unsigned artifacts and attaches them to a draft release. Release immutability is on, so a published release can't be changed.
- **Platform signing is done by a signer, on their own machine, with an account they hold or are authorized to sign with.** When the account belongs to someone else, its holder has agreed to July being signed with it, and the signing key is made for the signer and stays on the signer's machine. The organization doesn't hold an Apple Developer account or a Windows certificate, and signers' credentials never go into org secrets, Actions or this repository.
- **Release flow:**
  1. CI builds unsigned artifacts and attaches them to a draft release.
  2. The signer downloads them and signs them (on macOS, also notarizes and staples them).
  3. The signer uploads the signed artifacts to the draft release.
  4. A job in the `release` environment, approved by a maintainer, packages the update bundles from the signed artifacts and signs them with the updater key. Platform signing comes first; the updater signature comes last.
  5. A second maintainer checks the signatures and checksums of every file, then publishes the release.
- **Who signed what** is recorded in the release notes and in `SIGNERS.md`: the signer's GitHub handle, the Apple Team ID or the Windows certificate's thumbprint, and the name the account is registered to when it isn't the signer's own.
- Linux builds need no platform signing; the updater signature and published checksums cover them.
- If no signer is available for a platform, that platform's release waits, or ships clearly labelled as unsigned and is not offered through the updater.

### Notes for signers

- Your signing identity is public. Apple shows the account name, often a legal name, in "Developer ID Application: Name (TEAMID)".
- Changing the macOS signer changes the app's code identity. macOS may ask users again for permissions and for access to keychain items the app saved, including stored API keys. We keep one signer per platform where possible, and say so in the release notes when it changes.
- A new Windows certificate starts without SmartScreen reputation, so users see warnings again for a while.
- If you sign with someone else's account, don't sign in as them. Create the private key and certificate request on your machine and ask the account holder to issue the certificate from it. The key then never leaves you, and the holder can revoke that one certificate without touching anything else they've signed. On macOS, notarize with an App Store Connect API key rather than their Apple ID.

## The updater key

The Tauri updater key (minisign format) is the one key the organization owns. Its public key is built into every copy of July, so it must outlive any one maintainer.

- The private key and its password are secrets of the `release` environment, which only runs from `master` and requires a maintainer's approval.
- At least two maintainers each hold an offline backup of the key and its password. No single person holds the only copy.
- If the key is lost, existing installs can't be updated automatically and users have to download a new version by hand. If it's leaked, it must be replaced and users told the same way. Either case is announced in a pinned issue.

## Bootstrap period

The rules above assume at least three maintainers. While the fork was being set up there was one, so it ran on lighter rules for a short bootstrap period:

- The bootstrap maintainer could merge their own pull requests without another review (required approvals set to 0).
- Decisions this document gives to the maintainers, such as the name, the platforms and the CI setup, were the bootstrap maintainer's.
- Releases were pre-releases only. The bootstrap maintainer could publish a release marked as a pre-release, following the release flow above with two exceptions: no second maintainer checked it before publishing (step 5), and macOS and Windows builds could ship unsigned, labelled as unsigned in the release notes and kept out of the updater.

Everything else applied: pull requests for every change, no force pushes to `master`, and the policies in this repository.

The bootstrap period ended when the first two milestones (the llama.cpp update and the removal of default network calls to Jan's services) were merged, a Qwen4 model had loaded on a build from `master`, and two more maintainers had joined. Required approvals then went to 1, the `release` environment's approval rule was turned on, and the end is tagged `bootstrap-end`.

- Bootstrap started: 14 December 2026
- Bootstrap ended: 28 December 2026

## Changing this document

Changes to this document follow the "larger changes" rule above: an issue first, then a pull request once maintainers agree.
