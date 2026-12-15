# Changes from Jan

July is a modified version of [Jan](https://github.com/janhq/jan), created by Menlo Research and licensed under the Apache License 2.0.

July starts from Jan's `main` branch at commit [`49a84bd`](https://github.com/julyhq/july/commit/49a84bdeaebdfc0f36c00f252eb638f516a48432) (18 November 2026). The tag `fork-point-49a84bd` marks that commit. Every file changed after it has been modified by the July contributors; `git log fork-point-49a84bd..` lists each change, and `git diff fork-point-49a84bd -- <file>` shows how a file differs from Jan.

This file summarises the changes. The git history is the complete record.

## Unreleased

### Continuous integration

- Removed the workflows that published to Menlo's infrastructure, posted to Discord, injected analytics keys, signed with Menlo's Apple and Azure credentials, or ran on Menlo's self-hosted runners.
- Unsigned test builds for macOS, Windows and Linux, uploaded as workflow artifacts only, with the in-app updater turned off.

### Engine

- llama.cpp moves from b12359 to b13264, which adds support for Qwen4 models. The move includes upstream Jan's unmerged fixes for b12649 (commit `9dbca80`).

### Name and branding

- Renamed the app to **July**, with the identifier `io.github.julyhq.July` (`io.github.julyhq.July.ios` on iOS), the URL scheme `july://` and the publisher "July contributors".
- July stores its data and settings in its own folders, separate from Jan's, and no longer recovers configuration from Jan's folders.
- New placeholder icons.
- The About screen says July is a community fork of Jan and keeps the Menlo Research notice, and its links point to this repository.
- The Flatpak manifest uses the ID `io.github.julyhq.July`.
- The app's executable is `July` (`July.exe` on Windows), so the Dock, Activity Monitor and Task Manager name it July. Jan's was `Jan-Desktop`.
- The updater uses July's own signing key and checks this repository's releases only.
- The interface, its translations, the default assistant, the agent's identity and git author, the name July gives MCP servers and the local API server's description say July instead of Jan. Model names such as Jan V3.5 and links to Jan's documentation are unchanged.
- The contributing guides point to July's repository, issues and `master` branch, and no longer link to Jan's Discord or say that signed commits are required.
