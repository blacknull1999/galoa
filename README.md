# Galoa

Write a mathematics problem in words; the app states it in Lean 4, solves it, shortens the proof, then retells the solution in natural language. Plane geometry takes its own path: the built-in geometry prover finds the proof, draws the figure and explains each step. Whether a proof is right is decided by the Lean kernel or by the geometry prover's checker, not by AI.

![Reading](assets/screenshot.png)

## Install
Open `galoa-app-Setup.exe`. The app installs itself into your account, with no administrator rights. In **Settings**, choose an agent; to solve problems beyond plane geometry, turn on **Lean 4 + Mathlib** (about 10 GB, needs Git; 16 GB of RAM or more is recommended; the first time, the app takes about 40 more seconds to save a Mathlib snapshot so that later starts are fast). If a problem needs Lean and it is not installed, the app says so and keeps the problem, to continue once Lean is there. By default one Claude Code agent (Opus) works in two sessions, one after the other: a central one that remembers the whole problem, proves the easy lemmas itself and gives orders for the hard ones, and one that carries those orders out. You can have 1 to 4 agents, and each one more takes lemmas at the same time; click an agent to set its own **CLI** (Claude Code, Codex, Hermes), **Model**, **API key** and **API address**. With the key and address left empty, the agent uses the account signed in on this computer. Keys are encrypted by the operating system and given only to that agent's CLI.

## Use
1. **Chat**: talk with the AI about a problem as in any chat, or paste existing Lean code. If the problem is incomplete, the AI asks, with a few answers to click, then gives you the final problem to **Confirm and solve**; if it is already clear, solving starts by itself. The clip button attaches pictures, PDFs and text files. The microphone button takes speech, once you choose a language under **Voice input** in Settings (a download of about 35 MB; recognition runs on this computer). Turn on **Live chat** and the send button becomes a call button while the box is empty; the app falls silent when you speak over it (the reading voice is Vietnamese only). The **Model** button changes agent 1's model. Enter sends, Shift+Enter starts a new line.
2. The progress lines sit just above the **Chat** input box, one line of six steps for each running problem, hidden 30 minutes after it finishes: statement → solution → lemmas → splitting → shortening → prose. The square button stops and resumes; the three-dot button (also in the list on the left) moves a problem up or down, or deletes it.
3. **Reading** shows the prose in the app's language, the graph and the Lean code side by side: point at one place and all three light up. When every step is done, the **PDF** and **TeX** buttons let you preview, select, copy and download (the PDF is typeset from the TeX inside the app, no LaTeX needed; the TeX also compiles with `xelatex`). **Map** has every declaration; scroll to zoom, drag to move. **Council** shows the work as it happens: one agent states the problem, looks up related theorems in the Mathlib on this computer (by word rarity and by what the proofs of similar theorems use; no AI and no network), sees which goals remain after Lean applies them, solves the problem and cuts it into small lemmas, and any condition it had to add is written out; Lean proves what it can by itself, searching for chains of Mathlib theorems and trying the most promising first, and the agents share the rest; shortening and the final check use no AI. **Log** ends each run with the tokens and the money the problem has used so far, the tokens split into input, cache write, cache read (much cheaper) and output (an estimate at API prices, which Claude Code reports; Codex reports tokens only, a call that fails or is stopped counts its tokens without a price). **AI searches the internet** in Settings is off at first; turn it on and one agent (Claude Code or Codex) looks for a known solution or partial results before the lemmas are chosen, and its report appears in **Council**. Leave it off to see what the app finds by itself. A Haiku agent, if you have one, does the translating and file copying. **Lean** is the whole code file. **Log** is the log of the whole app. The button at the top left hides or shows the problem list.
4. **Geometry** (points, lines, circles): the AI recognises these when it reads the problem and translates them into the construction language; the app draws a trial figure to catch translation errors, finds a proof (usually in under a second, at most 2 minutes per part), an independent checker verifies every deduction, and the AI tells it in words. There are only three steps: statement → solution → prose. **Reading** has the figure: point at a step and the parts it mentions are highlighted. Compare **Given** with your problem, because the translation is by AI. Inequalities, areas, loci, extremal problems, solid geometry, and problems the geometry prover cannot solve go through Lean like algebra problems.

## Website
Turn on **Website** in Settings, then **Copy link** to share it: people use the app in a browser, while all the work still runs on this computer with the same problem list. If you have a VPS, put two files next to the SSH key `~/.ssh/galoa`: `galoa.vps` (one line, `user@host https://address`) and `galoa.hosts` (the host key of the VPS), and the app goes through it; the VPS only needs Caddy forwarding to `127.0.0.1:8711`. Without a VPS, a public link needs [cloudflared](https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/downloads/) (`winget install Cloudflare.cloudflared`); without cloudflared the link works on this computer only. If the network or a VPN blocks port 7844, the app says so and keeps trying. Every start makes a new link; it closes when you turn the website off, close the app or 24 hours pass. For one link that never changes and has no 24-hour limit, set up Vercel as described below. Anyone with the link can see every problem and solve with your agents, but cannot delete problems or touch agents, keys or computer settings.

### A fixed link with Vercel
The folder `vercel/` is a small site that sends visitors from one fixed address to the current link. The work still runs on this computer, so the app must be open with **Website** on, and cloudflared (or the VPS) is still needed.
1. On Vercel, import this repository with **Root Directory** set to `vercel`.
2. In the project, open **Storage**, create a private **Blob** store and connect it to the project.
3. Make a secret of 32 characters or more, for example with `openssl rand -hex 32`, and add it as the environment variable `GALOA_SECRET`. Deploy again.
4. Next to your SSH keys, create the file `~/.ssh/galoa.vercel` with one line: `https://your-site.vercel.app the-secret`.

Turn **Website** on and **Copy link** gives the fixed address. If that address leaks, change the secret in both places: the old link stops working. A page that is already open must be opened again after the app restarts.

## Command line, MCP, API
`"%LOCALAPPDATA%\Programs\Galoa\galoa.cmd" help` lists every command; `guide` is the full guide; `status` tells what is missing. To add it to Claude Code: `claude mcp add galoa -- "<path>\galoa-app.exe" mcp`; to Codex: `codex mcp add galoa -- "<path>\galoa-app.exe" mcp`. `feed` puts your own input straight into one step and continues from there (`state`, `solve`, `lemmas`, `split`, `shorten`, `explain`); `--until` stops after a step. For example, to shorten and check an existing proof: `galoa.cmd feed shorten - --problem "the problem in words" < proof.lean`. `serve` opens an HTTP API protected by a token, on this computer only. API keys can be set only with `agent_key` or in Settings. Data is in `%USERPROFILE%\.galoa-app\data`, shared by the app, the command line and MCP.

## Build
```
rustup target add wasm32-unknown-unknown
cargo build --release
cargo test
cargo test --release speed -- --nocapture
cargo test --release --test app -- --ignored --nocapture
cargo test real_tex -- --ignored
cargo test whole_flow -- --ignored --nocapture
cargo test --release -p porism
cargo test real_geometry -- --ignored --nocapture
```

`real_tex` compiles the TeX output and needs `xelatex`. `whole_flow` runs the whole pipeline with real Lean, real Codex and a fake AI endpoint; Lean must be downloaded and Codex installed. `porism` solves and rechecks the 30 IMO-AG-30 geometry problems. `real_geometry` solves a few real geometry problems with the Claude account on this computer.

## Structure
- `src/ui/` the self-drawn interface: `app` main frame, `view` the page of one problem, `rich` text with links, `map` graph layout, `figure` the reading page and figures of geometry problems, `paper` gathers a solution for print, `tex` reads TeX and typesets pages, `sheet` the PDF and TeX viewer
- `src/web.rs` the website's server; `src/os/web/` and `assets/web/` run the same `src/ui/` in the browser through WebAssembly, `page.js` only connects mouse, keyboard and network
- `vercel/` the fixed link: stores the current address and redirects to it
- `src/cli.rs` command line, MCP and API, sharing one command table
- `src/engine/` the work itself: `chat` conversation and settling the problem, `flow` the six steps, `geo` link to the geometry prover, `agent` one agent's loop and its saved session (a long one is shortened by itself), `memory` the notes that all agents of a problem share, `ai` calls the CLIs, `tools` Lean tools for agents (MCP, listening on this computer only), `log` the log, `files` attachments, `markdown` converts text pasted from the web, `ear`, `voice`, `zipformer`, `tongues` listening, `say`, `tts`, `phone` reading aloud, `live` and `turns` live chat, `lean` compiling, `graph` the graph and removing duplicates, `paper` writes PDF and TeX, `setup` downloads Lean
- `porism/` the geometry prover, usable on its own: `language` construction language, `engine` finds proofs, `check` the independent checker, `show` tells and draws
- `src/os/` the parts specific to Windows, macOS and Linux
- `benchmarks/` problem sets and results for translating problems into Lean; `benchmarks/geometry/` 261 geometry problems with proofs
- `assets/Export.lean` exports expression trees from Lean; `assets/template.tex` the TeX template for every problem; `tests/fixtures/` samples and tests
