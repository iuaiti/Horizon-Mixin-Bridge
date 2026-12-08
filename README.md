# Horizon Mixin Bridge (HMB)

<p align="center">
    Bringing native mixin capabilities to Horizon WASM mods.
</p>

> [!IMPORTANT]
> **Status: v0.1 core implemented.** `hmb-protocol`, `hmb-sdk`, and
> `hmb-native` compile and test standalone, with no Horizon SDK dependency
> yet. Wiring `hmb-native` into the Horizon engine (mixin / Wasmtime
> linker) is pending upstream verification — see the status table below.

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
| `hmb-protocol` | Implemented — standalone-compiling v0.1 core (no Horizon SDK dependency yet) |
| `hmb-sdk` | Implemented — standalone-compiling v0.1 core (no Horizon SDK dependency yet) |
| `hmb-native` | Implemented — standalone-compiling v0.1 core (no Horizon SDK dependency yet) |
| Engine mixin / Wasmtime linker wiring | Pending upstream verification (the `horizon-rust` GitHub org is currently flagged; see SPEC §3) |
| Audio / UDP domains (`hmb:audio.*`, `hmb:net.udp/v1`) | Specified in SPEC §5.4, not yet implemented |

> [!NOTE]
> Builds run on GitHub Actions. The Horizon SDK (`mod_api`) is not yet
> vendored, so the transport codec is a standalone placeholder, to be swapped
> for `mod_api` `Wire` once upstream verification (SPEC §3) completes.

## Crates

| Crate | Path | Targets | Responsibility |
|---|---|---|---|
| `hmb-protocol` | [`crates/hmb-protocol`](crates/hmb-protocol) | `wasm32` + native | Shared wire schemas, domain/op IDs, capability descriptors, limits, and `HmbError`. Zero engine internals. |
| `hmb-sdk` | [`crates/hmb-sdk`](crates/hmb-sdk) | `wasm32` + native | Public Style B API consumed by mod authors; capability checks degrade gracefully when `hmb-native` is absent. |
| `hmb-native` | [`crates/hmb-native`](crates/hmb-native) | native only | Horizon native mod: mixin shims, host transport, phase/permission policy, domain dispatch. Engine wiring pending (above). |

Workspace members: `hmb-protocol`, `hmb-sdk`, `hmb-native`.

## Quick start

```bash
cargo test --workspace
cargo build --workspace
python3 scripts/check.py
```

CI runs the same commands on GitHub Actions.

## Usage

Minimal consumer pattern (SPEC §5.1): check the capability first, and degrade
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

- [x] v0.1 core: `hmb-protocol`, `hmb-sdk`, `hmb-native` standalone-compiling crates
- [ ] v0.1 services bridge in the engine: mixin / Wasmtime linker wiring (pending upstream verification, SPEC §3)
- [ ] v0.2 — `hmb:entity_part/v1` EntityPart bridge
- [ ] v0.3+ — `hmb:ext.*` curated engine mixin extensions
- [ ] Optional — `hmb:audio.*` / `hmb:net.udp/v1` hardware I/O and voice transport (SPEC §5.4)

See [SPEC.md](SPEC.md) for the full architecture specification.

## License

This project is licensed under the [MIT License](LICENSE).

---

<p align="center">
  Built for the Horizon ecosystem.
</p>
