# Contributing

Thanks for taking the time. This is a small, deliberately narrow tool: it sends and decodes OCPP 1.6J / 2.0.1 frames between a charge point and a CSMS, on your own machine. Most contributions fall into one of three buckets — a frame that behaves wrong, a charger that speaks in a way the codec does not expect, or a translation.

Issues are as welcome as pull requests. A good frame dump is often worth more than a patch.

## Before you open an issue

The useful bug report has five things in it:

1. **Which side is the simulator on** — virtual charge point (outbound to your CSMS) or local mock CSMS (inbound from a real charger).
2. **Protocol version** — 1.6J or 2.0.1. They are different protocols with different action names; "OCPP" alone is not enough.
3. **What you expected and what happened** — one sentence each.
4. **The frames** — export the log (the download icon next to the frame counter) and attach it, or paste the relevant 5–10 lines.
5. **Who the other end is** — CSMS product and version, or charger make/model and firmware if you can share it. If you cannot, say so; we work without it.

Redact anything you must redact, but keep the JSON structure intact — a frame with `"***"` in place of an idTag is still diagnostic, a frame with fields deleted is not.

If the problem only shows up with credentials or a private URL, use **Generate diagnostic report** in the app instead: it masks Basic auth, charge point IDs and query parameters locally before anything is written.

## Ways to help

| You have | Do this |
|---|---|
| A charger that sends something odd | Open a bug with the frame dump. If the codec is wrong, it gets fixed for everyone. |
| A CSMS behaviour you can reproduce | Same — a bug report with the exchange is the fastest path. |
| A missing action or field | Feature request. Say which protocol version and which use case; a partial implementation is fine if it is labelled. |
| A translation or a clearer error message | Pull request. The UI is bilingual (zh / en) by design; more languages need a maintainer to keep them current, so ask first. |
| A security issue | Do not open a public issue. Mail contact@linkchargehub.com and give us a few days before disclosing. |

## Development

```bash
git clone https://github.com/cuckooabcli-tech/charge-simulator.git
cd charge-simulator
npm install

npm run dev          # frontend only, http://localhost:1420
cargo test -p ocpp-core
npx tauri build      # full desktop app -> src-tauri/target/release/bundle/nsis/
```

`npm run dev` alone gives you the interface, but the actions that touch the network go through the Rust layer — start the full app (`npx tauri build` once, then run the binary, or `npx tauri dev` for a hot-reloading desktop window) when you are testing protocol behaviour.

Requirements: Node 20+, Rust 1.77+, and on Windows the Visual Studio C++ Build Tools plus the WebView2 runtime.

## Where things live

| Path | What it owns |
|---|---|
| `crates/ocpp-core/src/frame.rs` | The OCPP-J envelope: `[2, id, action, payload]`, parsing, error mapping |
| `crates/ocpp-core/src/actions.rs` | Action catalogue per protocol version, required payload fields |
| `crates/ocpp-core/src/respond.rs` | Response bodies the mock CSMS sends back |
| `crates/ocpp-core/src/auth.rs` | HTTP Basic auth handling for CSMS endpoints that need it |
| `crates/ocpp-core/src/redact.rs` | Masking rules used by the diagnostic report — anything new that can carry a secret belongs here |
| `src-tauri/src/state.rs` | Session state, the local WebSocket server, event fan-out to the UI |
| `src-tauri/src/commands.rs` | The `invoke` surface between React and Rust |
| `src/App.tsx` | The whole interface: session form, frame log, self-check, report |

Protocol logic belongs in `ocpp-core`, not in `App.tsx`. If you find yourself parsing JSON in the frontend, that is a sign it should move down a layer.

## Pull requests

- One logical change per PR. A codec fix bundled with a styling change is two PRs.
- Say what you tested against: a specific charger, SteVe, your own CSMS, or unit tests only. "Tested against a real charger" and "tested against my own mock" carry different weight — both are fine, just label them.
- New protocol behaviour needs a test in `ocpp-core`. The existing suite is small and honest; keep it that way rather than adding a test framework.
- Run `cargo test -p ocpp-core` and `npm run build` before pushing. Both are fast.
- UI strings go in both languages, or the PR will be asked to add the second one.
- Commit messages: a short imperative subject (`fix: reject BootNotification with empty chargePointVendor`). No strict convention beyond that.

## What will not be merged

This is a local debugging tool, and that shapes what belongs in it:

- **Telemetry, analytics, crash reporting, "anonymous usage stats."** The app makes exactly two outbound calls — an optional version check and a report you explicitly submit. That is the whole list.
- **A cloud relay.** The online tester at [linkchargehub.com/en/ocpp-test/](https://linkchargehub.com/en/ocpp-test/) covers that case; this repository stays offline-first.
- **Charger hardware support, firmware, or installer work.** We do not manufacture or service hardware, and neither does this codebase.
- **Bundled vendor SDKs or binary blobs** without a licence that permits redistribution.
- **A rewrite of the frame model** without an issue first. It is small on purpose; the shape is load-bearing for the redaction and the self-check.

## Licence

By contributing you agree that your contribution is licensed under the [MIT licence](LICENSE), the same terms as the rest of the repository.

---

Maintained by [LinkChargeHub](https://linkchargehub.com/en/). If this tool saved you an afternoon, a star or a frame dump in an issue is the most useful thing you can give back.
