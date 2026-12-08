# Horizon Mixin Bridge (HMB)

<p align="center">
    Bringing native mixin capabilities to Horizon WASM mods.
</p>

> [!IMPORTANT]
> **Status: v0.1 core implemented.** `hmb-protocol` and `hmb-sdk` are
> standalone crates in the root workspace; `hmb-native` is a standalone
> launcher mod (`mod-hmb`) pinned to Horizon
> `11cd4438f756aa5ed1fb90802dfde0cf7a9e38be` (mixins
> `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`) with a verified HEAD mixin
> row. Because the launcher refuses workspace dependencies, the
> protocol/SDK surface is vendored into `hmb-native` as
> `src/vendored/protocol.rs` / `src/vendored/sdk.rs`. The WASM transport
> (`hmb_call` namespace) is still blocked
> upstream: the instantiation seam is not mixinable on this build — see
> the status table below.

## What is HMB?

**Horizon Mixin Bridge (HMB)** is a native extension framework for
[Horizon](https://github.com/horizon-rust): it bridges selected native-only
capabilities — the `#[service]` host areas, `EntityPart`, and curated engine
mixins — to sandboxed WASM mods through stable, versioned, semantic domains
(Style B), without duplicating what Horizon `mod_api` already exposes to WASM.

HMB does not replace Horizon's native or WASM modding systems. It complements
them by making selected native capabilities accessible to WASM mods, so mods
stay in the WASM ecosystem without Horizon being rebuilt per mod.

## Status

| Component | Status |
|---|---|
| `hmb-protocol` | Implemented — standalone-compiling v0.1 core |
| `hmb-sdk` | Implemented — standalone-compiling v0.1 core |
| `hmb-native` | Implemented — standalone `mod-hmb` launcher mod (vendored protocol/SDK modules, unconditional Hooks, only dependency `horizon-mod-api` at `.horizon/sdk/api/crates/horizon-mod-api`), one verified HEAD mixin |
| Engine mixin / Wasmtime linker wiring | Mixin row verified (HEAD on `tick_block_entities`); WASM transport blocked: `WasmMod::instantiate` is `pub(crate)` with no `#[replaceable]` marker, mixin refused (SPEC §3.2) |
| Audio / UDP domains (`hmb:audio.*`, `hmb:net.udp/v1`) | Specified in SPEC §5.4, not yet implemented |

> [!NOTE]
> Builds run on GitHub Actions. The transport codec is a standalone
> placeholder mirroring `mod_api` `Wire`. `cargo test --workspace` covers
> `hmb-protocol`/`hmb-sdk`; the verify workflow generates the fetched-SDK
> layout (`.horizon/sdk/api/`) from the pinned Horizon checkout with
> `tools/sdk_api_source.py` and compiles `hmb-native` against it — the
> same layout `cargo horizon-mod` fetches and the launcher builds from.

## Crates

| Crate | Path | Targets | Responsibility |
|---|---|---|---|
| `hmb-protocol` | [`crates/hmb-protocol`](crates/hmb-protocol) | `wasm32` + native | Shared wire schemas, domain/op IDs, capability descriptors, limits, and `HmbError`. Zero engine internals. |
| `hmb-sdk` | [`crates/hmb-sdk`](crates/hmb-sdk) | `wasm32` + native | Public Style B API consumed by mod authors; capability checks degrade gracefully when `hmb-native` is absent. |
| `hmb-native` | [`crates/hmb-native`](crates/hmb-native) | native only | Horizon native mod: mixin shims, host transport, phase/permission policy, domain dispatch; vendors protocol/SDK modules because launcher mods cannot use workspace deps. Engine wiring pending (above). |

Workspace members: `hmb-protocol`, `hmb-sdk`. `hmb-native` is intentionally outside the root workspace: it is a standalone launcher mod whose only dependency is the fetched SDK under `.horizon/sdk/api/`.

## Quick start

```bash
cargo test --workspace
cargo build --workspace
python3 scripts/check.py
python3 scripts/pack_hmod.py
```

CI runs the same commands on GitHub Actions.

## Usage

Minimal consumer pattern (SPEC section 5.1; compilable example: `crates/hmb-sdk/examples/welcome_stats.rs`): check the capability first, and degrade
gracefully if `hmb-native` is not installed.

> [!IMPORTANT]
> Draft example, pending `surface.json` verification of the exact
> `#[service]` signatures.

```rust
use mod_api::{Hooks, PlayerLoggedInEvent, ServerHost, Text};

#[derive(Default)]
struct WelcomeStatsMod;

#[mod_api::horizon_mod]
impl Hooks for WelcomeStatsMod {
    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        // Degrade gracefully when hmb-native is absent
        if hmb_sdk::has_capability("hmb:services.server/v1") {
            if let Ok(levels) = hmb_sdk::services::server::list_levels(host) {
                if let Some(player) = host.player(event.player) {
                    let msg = format!("Welcome, {}! Active dimensions: {}", event.name, levels.len());
                    let _ = player.tell(host, Text::literal(msg));
                }
            }
        }
    }
}
```

## Roadmap

- [x] v0.1 core: `hmb-protocol`, `hmb-sdk` standalone crates + `hmb-native` as standalone `mod-hmb` launcher mod
- [ ] v0.1 services bridge in the engine: WASM transport namespace (blocked upstream, SPEC §3.2); native mixin structure verified
- [ ] v0.2 — `hmb:entity_part/v1` EntityPart bridge
- [ ] v0.3+ — `hmb:ext.*` curated engine mixin extensions
- [ ] Optional — `hmb:audio.*` / `hmb:net.udp/v1` hardware I/O and voice transport (SPEC §5.4)

See [SPEC.md](SPEC.md) for the full architecture specification. For installation, building, testing, code usage, and troubleshooting, see the complete usage guide: [docs/USAGE.md](docs/USAGE.md).


## License

This project is licensed under the [MIT License](LICENSE).

---

<p align="center">
  Built for the Horizon ecosystem.
</p>
