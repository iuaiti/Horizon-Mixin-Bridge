# Changelog

All notable changes to Horizon Mixin Bridge (HMB) are documented here.

## [0.1.0] - 2026-12-08

### Added
- `hmb-protocol` v0.1 core: domain/op constants, `HmbError`, limits, standalone LE codec (`MAX_WIRE_BYTES = 1 MiB`, `MAX_DEPTH = 32`).
- `hmb-sdk` v0.1 core: `Transport` trait, capability probes (`is_available`, `has_capability`, `capabilities`, `protocol_version`), service helpers.
- `hmb-native` as standalone launcher mod `mod-hmb`: vendored protocol/SDK modules, `PermissionPolicy` (deny-by-default for `services.server:commands.run`, `services.server:runtime_levels.delete`, `audio.mic:stream`, `net.udp:send`), `HmbNative::dispatch`, session `Hooks` (epoch advance on `client_player_logging_in`).
- Verified HEAD mixin row `tick_head` on `horizon_client::game::block_entity_ticks::Game::tick_block_entities` (pins: Horizon `11cd4438f756aa5ed1fb90802dfde0cf7a9e38be`, mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`).
- Native harness `dispatch_line("domain|op|payload_hex")` in `hmb-native` for direct dispatch/policy validation without the WASM transport.
- `.hmod` packaging (`scripts/pack_hmod.py`) and GitHub Actions CI/Release/Verify workflows.

### Known limitations
- `hmb:core/v1` ops are implemented end-to-end. Engine-backed ops return explicit errors (`BackendUnavailable` / `UnsupportedOp`) until the upstream WASM seam (`WasmMod::instantiate` `#[replaceable]`) opens; "v0.1 core implemented" therefore means the crates/protocol/dispatch, not a callable WASM feature surface yet.
- Audio (`hmb:audio.*`) and UDP (`hmb:net.udp/v1`) domains are SPEC-only.

## Compatibility policy

- Domains are versioned (`hmb:<name>/v<N>`). Within `/v1`, op IDs once published are never reused or renumbered; payloads may only gain trailing fields through a new domain version.
- `PROTOCOL_VERSION` (`hmb-protocol`) is bumped on any wire-incompatible change; a new domain version ships instead of mutating `/v1`.
- Upstream pins live in `crates/hmb-native/horizon-mod.toml` (`[native] horizon` / `mixins`). A pin bump is a breaking-change candidate: it must be accompanied by a Verify workflow run and a `surface_hash` diff note in this changelog.
- Vendored copies under `crates/hmb-native/src/vendored/` are generated from the reference crates by `scripts/sync_vendored.py`; CI fails on drift (`tests/test_vendored_sync.py`).
