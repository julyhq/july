# Privacy

**July's rule: nothing leaves your computer unless you start it or have opted in.** July has no analytics of its own and doesn't add any.

This file lists every network destination July can contact, and what triggers it. If you find a connection that isn't listed here, please [open an issue](https://github.com/julyhq/july/issues); if it sends personal data, report it privately as described in [SECURITY.md](SECURITY.md).

> **Status: first draft.** July inherited Jan's code, and some of Jan's default connections are still in it. They're listed under [Still being removed](#still-being-removed), and removing them is the project's second milestone. This list was compiled by reading the code and will be checked against a network trace before the first release.

## What stays on your computer

- Your conversations, assistants, settings, downloaded models and documents you attach.
- Models you run locally. Local inference with the bundled llama.cpp engine makes no network requests.
- API keys you enter for cloud providers, stored on your computer.

## Connections you start

These happen only when you do something that needs them.

| Destination | When | What is sent |
|---|---|---|
| Hugging Face (`huggingface.co` and its file CDN) | You search for or download a model | Search terms, model and file names; your Hugging Face token if you set one |
| Cloud model providers you configure (OpenAI, Anthropic, Mistral, Groq, DeepSeek, Azure OpenAI, others) | You chat with one of their models, or sign in to one | Your messages, attachments and tool results for that conversation, and your API key for that provider |
| Web search provider you choose (Exa by default, or Brave, Tavily, SearXNG, You.com and others) | A model uses the web search tool in a conversation | The search query, and your key for that provider |
| Web pages | A model fetches a page with the web fetch tool, or you open a link | A normal web request for that page |
| MCP servers you add | A model calls one of their tools | Whatever the tool call contains. Servers started with `npx` or `uvx` are downloaded from npm or PyPI the first time |
| `github.com` | You click a link to this repository, or (after the first release) July checks for updates | For update checks: a request for the release metadata file |

The local API server (`localhost:1337`) listens on your own computer only unless you change that setting.

## Still being removed

These are Jan's defaults, which July still has today. They are being removed before July's first release.

| Destination | What happens now | Plan |
|---|---|---|
| `apps.jan.ai` (Hugging Face proxy) | Model downloads from Hugging Face are routed through Jan's servers. Your Hugging Face token is sent along with them, with a session ID derived from your computer's hostname | Download straight from Hugging Face |
| Update check | The app checks for updates every hour, with a persistent session ID in the request. July's builds point this at this repository's releases, not Jan's servers, but the ID is still sent | Drop the ID; check only when you allow it |
| `delta.jan.ai`, `apps-nightly.jan.ai` (CLI updater) | The `jan` CLI checks Jan's servers for its own updates, with a persistent install ID stored in `~/.jan/cli_telemetry.json`. Setting `JAN_CLI_NO_UPDATE_CHECK` turns it off | Remove, or point at July's releases with signature checks and no ID |
| `www.google.com/s2/favicons` | Icons for web search providers and links are fetched from Google, which reveals which sites you look at | Bundle the provider icons; no remote favicons |
| PostHog | The analytics code is still present but inactive: July's builds have no analytics key, and it only ever ran after you opted in | Remove the code and its hosts from the content security policy |

## Changes to this file

Any change that adds a network destination must update this file in the same pull request.
