# Introduction

**telorama** is an OpenTelemetry-native, embed-first visualization engine written in Rust.

An AI agent describes the diagram it wants in a small, versioned JSON document called a **scene spec**. `telorama` validates that spec against machine-enforced honesty rules, computes all derivations and layout deterministically, ranks what an investigator should look at first, and renders finished diagrams for AI chats, pull requests, terminal exports, or standalone HTML pages.

<div class="theme-img-light">
  <img alt="A live agent session stepping through its frames" src="media/frames.gif">
</div>
<div class="theme-img-dark">
  <img alt="A live agent session stepping through its frames in dark theme" src="media/frames-dark.gif">
</div>

<div class="theme-img-light">
  <img alt="How telorama works" src="media/how-it-works-light.svg">
</div>
<div class="theme-img-dark">
  <img alt="How telorama works in dark theme" src="media/how-it-works-dark.svg">
</div>

## Install in seconds

```sh
# Prebuilt release binaries (Linux & macOS, verifies SHA256SUMS)
curl -fsSL \
  https://raw.githubusercontent.com/david-engelmann/telorama/main/install.sh | sh

# Or via cargo-binstall / crates.io
cargo binstall telorama telorama-mcp
cargo install telorama telorama-mcp --locked

# Inspect your latest local Claude Code or Codex session immediately
telorama sessions
telorama agent --latest --html > session.html
```

## Two readers, one truth

Observability MCP servers stop at raw data and deeplinks to a vendor UI. Generic chart MCP servers wrap a JavaScript library and return static images without OpenTelemetry semantics. `telorama` puts one shared truth layer behind both readers:

- **Humans** inspect high-contrast, colorblind-safe Okabe-Ito diagrams rendered in light or dark themes.
- **Agents** read the exact same derived truths (`Look here first` findings ranked `errors → latency → fanout → wait → cost → thrash → cache`, evidence points, and real exemplar IDs) in `structuredContent` or JSON.

Neither reader is asked to guess, and neither surface can disagree with the other.

## Explore the showcase

- [Visual Families](visual-families.md) shows every panel family rendered from the test fixtures.
- [Static Gallery](https://david-engelmann.github.io/telorama/gallery/) shows all 17 committed scenes in both light and dark themes.
- [Verdict Studio](https://david-engelmann.github.io/telorama/viewer/) lets you step through recorded incident and session investigations interactively, or drop your own trace/session file directly into the [Zero-Server WASM Sandbox](https://david-engelmann.github.io/telorama/viewer/#sandbox).
