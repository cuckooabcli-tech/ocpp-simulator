## What this changes

<!-- One paragraph. If it fixes an issue, write "Fixes #123". -->

## Which side it affects

- [ ] `crates/ocpp-core` (frame codec, action catalogue, responses, redaction)
- [ ] `src-tauri` (session state, local WebSocket server, invoke surface)
- [ ] `src/` (interface)
- [ ] Docs / build / packaging only

## How it was tested

<!-- Pick the ones that apply, delete the rest. Be specific: which charger, which CSMS, which version. -->

- [ ] `cargo test -p ocpp-core` passes
- [ ] `npm run build` passes
- [ ] Tried against a real charger — make / model / firmware:
- [ ] Tried against a CSMS — product / version:
- [ ] Tried against the built-in mock only
- [ ] Not tested at runtime (docs or build change)

## Checklist

- [ ] New protocol behaviour has a test in `ocpp-core`
- [ ] New UI strings exist in both `zh` and `en`
- [ ] No telemetry, analytics or network calls added
- [ ] No secrets left in the diff, the tests or the screenshots
