# Docs sources from Jan

This folder holds the sources of Jan's documentation, kept as reference material while July's own documentation is written in the [wiki](https://github.com/julyhq/july/wiki). Most of it still describes July accurately, apart from the name, download links and Jan's hosted services.

- `src/pages/docs/desktop/`: the desktop app
- `src/pages/docs/agent/`: the `jan` CLI and agent. `src-tauri/jan-cli/tests/adk_examples.rs` checks that the code blocks quoted from `examples/adk/` still match the examples.
- `llamacpp-diagnostics/`: design notes for the llama.cpp engine diagnostics.

The pages are MDX written for Jan's Nextra website, so imports such as `@/components/...` and some components don't render on GitHub. The website itself (its Next.js build, theme, blog, changelog, handbook and research pages) was Jan's and is not part of July; it is still in the git history (`git show fork-point-49a84bd:docs`) if you need it.
