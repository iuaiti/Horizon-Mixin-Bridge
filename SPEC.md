# Horizon Mixin Bridge (HMB) — Architecture Specification

- **Status:** `v0.1.0-draft` (Architecture planning; implementation pending upstream verification)
- **Target Engine:** Horizon (Minecraft: Java Edition `26.3` in Rust)
- **Horizon SDK Baseline:** Commit `11cd4438f756aa5ed1fb90802dfde0cf7a9e38be` (2026-12-06), `package_format = 6`, `surface_hash = c29e23458b3acddd87c25a24d7699b97`, mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`
- **Toolchain Baseline:** Rust `1.99.1` (MSRV `1.95`, Edition `2024`), `content_api = 0.2`
- **Upstream Note:** The `horizon-rust` GitHub organization is currently flagged and awaiting appeal; transport hooks and exact `surface.json` service signatures remain marked for verification once the engine source or local `$SDK` bundle is accessible.

---

## 1. Problem Statement, Goals & Non-Goals

### 1.1 Background: What Horizon WASM Already Supports

Horizon 26.3 (`horizon-mod-api` / `mod_api`) already provides a rich sandboxed WebAssembly target (`mod.wasm`) with parity across most gameplay systems:

- **819 hooks** in `surface.json`; contracts: `listen`, `cancel`, `collect`, `replace`; across server, client, and shared sides).
- **1,814 handle methods** (`LevelRef`, `PlayerRef`, `EntityRef`, `ChunkRef`, `BlockEntityRef`, `MenuRef`, etc.) — all marked `wasm: true`.
- **Client & Rendering APIs:** `DrawContext`, `BlockEntityDrawContext`, `WorldDrawContext`, `SectionGeometry`, `KeyMappings`, `ArmPoses`, `Screens`, `Effects`.
- **Data & Networking:** `Capabilities` (`ITEMS`, `FLUIDS`, `ENERGY`, `STORAGE`, and variants), `PayloadCodec`, `Attachments`, `CraftingRecipeKind`, `Parts` (block, item, block entity, menu, fluid).

HMB **must not duplicate** APIs that `mod_api` already exposes to WASM.

### 1.2 Real Gaps HMB Targets

HMB specifically addresses the capabilities restricted to native mods or engine internals:

1. **All `#[service]` Host Areas (`host/services.rs`, `host/tags.rs`):**
   - `ServicesServerHost`: `commands()`, `levels()`, `messages()`, `players()`, `profiles()`, `runtime_levels()`.
   - `ServicesClientHost`: `instance_groups()`, `client_session()`, `render_assets()`.
   - `tags()` service accessor.
2. **Native-Only Parts (`EntityPart`):**
   - `vocab/src/parts/entities.rs` is unavailable on WASM (`spawn_cluster_size`, `is_shearable`, `on_sheared`, `general_entity_tick`, `register_goals`, `register_behaviors`).
3. **Engine Mixins Beyond the 819 Built-In Hooks:**
   - Curated behaviors requiring `horizon-mixins`, `internals.json`, `loops.json`, or `#[replaceable]` targets that are not yet exposed through `surface.json`.

### 1.3 Design Philosophy: Style B (Semantic High-Level Modular Bridge)

HMB adopts **Style B** (analogous to Fabric API / Paper API) rather than exposing raw bytecode/source mixin injection to WASM:

- **Semantic, Versioned Domains:** Expose stable, intent-driven APIs (`hmb:services.server/v1`, `hmb:entity_part/v1`) so internal Horizon refactors only require updating `hmb-native`, never recompiling downstream `mod.wasm` mods.
- **Composable Primitives:** Prefer composable registrations (`Modifier`, `Layer`, `Priority`, ordered filters) over destructive `OVERWRITE` semantics so multiple WASM mods coexist safely.
- **Upstream Graduation Path:** Whenever Horizon upstream natively unlocks a capability for WASM, HMB delegates that domain module directly to `mod_api` (or deprecates the HMB shim) without breaking existing WASM callers.

### 1.4 Explicit Non-Goals

- **No Separate Embedded WASM Runtime:** HMB runs inside Horizon's existing Wasmtime sandbox (`horizon_mod_wasm`) and respects its `.horizon-cache/wasm` pipeline and memory/budget limits.
- **No Raw Pointers or Arbitrary Runtime Mixins:** WASM mods cannot declare arbitrary `[[internals]]`, inject into arbitrary unshimmed Rust symbols, or dereference host memory.
- **No Weakening of OS / Filesystem / Arbitrary-Network Sandbox:** Raw filesystem paths, host-exit APIs (`instance_dir`, `world_dir`, `request_world`, `request_client_quit`, `TextClick::OpenFile`), and **unrestricted arbitrary network sockets** remain strictly blocked; WASM continues using `strict_math` instead of native-only `java_math`. Any future hardware I/O (microphone/playback) or low-latency UDP support is strictly opt-in, permission-gated, and server-IP pinned (see Section 5.4).
- **No Synchronous Per-Cell WASM Worldgen Hot-Loops:** `BiomeSource::noise_biome` (queried allocation-free per 4×4×4 cell), `DensityFunction`, and `ChunkGenerator::build_terrain` execute in parallel worldgen workers and will **not** invoke synchronous WASM callbacks per cell. Any future worldgen bridge must be purely declarative/data-driven.

---

## 2. Workspace & Crate Architecture

### 2.1 System Topology

```text
+-------------------------------------------------------------------------+
| Horizon Engine (Rust 26.3) + horizon_mod_wasm (Wasmtime Sandbox)        |
|                                                                         |
|   +-------------------------------+     +---------------------------+   |
|   | hmb-native (Native Mixin Mod) |     | WASM Dependency Group     |   |
|   | - horizon-mixins hooks        |     | (dylink.0 shared memory)  |   |
|   | - Capability & Policy Gate    |     |                           |   |
|   | - Phase / Re-entrancy Guard   |     |  +---------------------+  |   |
|   | - Domain Dispatchers          |     |  | Consumer mod.wasm   |  |   |
|   +---------------+---------------+     |  +----------+----------+  |   |
|                   ^                     |             | uses        |   |
|                   | "hmb" host imports  |             v             |   |
|                   | (blocked upstream)     |  +---------------------+  |   |
|                   +---------------------+--+ hmb-sdk             |  |   |
|                                         |  +----------+----------+  |   |
|                                         +-------------|-------------+   |
+-------------------------------------------------------|-----------------+
                                                        v
                                             +---------------------+
                                             | hmb-protocol        |
                                             | (Wire schemas, IDs, |
                                             |  HmbError, shared)  |
                                             +---------------------+
```

### 2.2 Why a Three-Crate Split Is Required

Horizon builds and links WASM and native mods through incompatible mechanisms:

- **WASM Mods:** Dependency groups link as core Wasm shared modules via `dylink.0`, sharing one linear memory (`GROUP_BUDGET_BYTES = 256 MiB`), one function table, and one `horizon-wasm-std` instance.
- **Native Mods:** Built via Cargo workspace staging as native `rlib`/dylib artifacts linked against `horizon_client`, `horizon_mod_host`, and `horizon-mixins`.

Because a `dylink.0` WASM dependency group cannot link native-only `rlib` crates or `horizon-mixins` targets, HMB splits cleanly into:

| Crate | Target(s) | Responsibility |
|---|---|---|
| `hmb-protocol` | `wasm32` + `native` | Shared `mod_api::Wire` request/response structs, domain/op IDs, capability descriptors, limits, and `HmbError`. Zero engine internals. |
| `hmb-sdk` | `wasm32` + `native` | Public Style B API consumed by mod authors. Requires Horizon Host witness parameters (`&dyn Host`, `&mut dyn ServerHost`, `&mut dyn ClientHost`). |
| `hmb-native` | `native` only | Compiled once as a Horizon native mod. Installs `horizon-mixins` shims, registers host transport, enforces phase/permission policies, and dispatches to Horizon internals. |
| `examples/` | `wasm32` + `native` | Minimal reference mods demonstrating `hmb-sdk` usage and `if_installed!` fallback behavior. |

### 2.3 Native Pass-Through Mode

Horizon encourages dual-target mod crates (`#[cfg(target_arch = "wasm32")]` vs native from one source). When a mod depending on `hmb-sdk` is compiled **natively** (`#[cfg(not(target_arch = "wasm32"))]`), `hmb-sdk` compiles to thin pass-through calls directly invoking `mod_api` (or an in-process local backend for `hmb:ext.*`), eliminating `Wire` serialization and FFI hop overhead.

---

## 3. Transport Layer & Wire ABI Contract

### 3.1 Codec: Reusing `mod_api::Wire`

HMB reuses Horizon's native-to-WASM `Wire` serialization format (`horizon-mod-vocab/src/wire`):

- Little-endian, self-delimiting (`u32` lengths, `Option` tag byte, `u32` enum cases, fields in declaration order).
- Deterministic FNV layout hashes validated across host/guest boundaries.
- Depth bounds enforced natively (`MAX_DEPTH = 32` structural, `512` for `Text` and `Tag` trees).
- Seamless pass-through of existing Horizon handles (`PlayerRef`, `EntityRef`, `LevelRef`, `ChunkRef`, `BlockEntityRef`, `Text`, `ItemStack`, `Identifier`) without inventing a parallel serialization format.

### 3.2 Pluggable `Transport` Trait

`hmb-sdk` talks to a thin internal `Transport` abstraction so the concrete engine mechanism can be selected or swapped once Horizon source inspection is complete:

1. **Option A — Native `mod_points` / `POINTS` Interop: DEAD on `11cd4438`.**
   `crates/horizon-mod-points` is an empty crate upstream: the game's injection
   points were removed (#19576), and the shipped `points.json` is `{"points": []}`.
   The SDK still passes the library to every native build (`--extern mod_points`)
   only so launchers released before the removal keep working. Do not build on
   `mod_points`.
2. **Option B — Wasmtime Linker Namespace (BLOCKED on `11cd4438`, needs upstream):**
   Guest imports use module `"horizon"` only (`Group::link_cached_with` in
   `horizon-mod-wasm/src/runtime.rs`; boundary imports resolve via
   `boundary::import_by_name`), so an `"hmb"` host module has no sanctioned
   mount point today: `WasmMod::instantiate` is `pub(crate)`, absent from
   `functions.json`, and carries no `#[replaceable]` marker, so a
   `[[native.mixin]]` on it is refused with `E_MIXIN_NOT_REPLACEABLE`. The path
   is unblocked when upstream marks the instantiation seam replaceable or
   ships a sanctioned extension point; until then `hmb_call`/`hmb_reply` below
   remain conceptual.

```rust
// Conceptual WASM host import ABI under module "hmb" (blocked: see Option B above)
extern "C" {
    /// Invokes a bridged operation.
    /// Returns packed status/length u64; if response > out_cap, guest pulls remainder via hmb_reply.
    fn hmb_call(
        domain_id: u32,
        op_id: u32,
        in_ptr: u32,
        in_len: u32,
        out_ptr: u32,
        out_cap: u32,
    ) -> u64;

    /// Copies a buffered oversized reply (up to 1 MiB limit) into guest linear memory.
    fn hmb_reply(out_ptr: u32, out_cap: u32) -> u32;
}
```

- When `hmb-native` is **not** installed, WASM mods that declare HMB optional can gate calls using Horizon's `if_installed!` / `hmb::is_available()` (Option B), avoiding unresolved import trap when HMB is marked optional).

### 3.3 Capability Negotiation & Versioning

- **Domain Identifiers:** String + hashed `u32` ID (`"hmb:core/v1"`, `"hmb:services.server/v1"`, `"hmb:services.client/v1"`, `"hmb:entity_part/v1"`).
- **Handshake / Query:**
  - `hmb::protocol_version() -> u32`
  - `hmb::is_available() -> bool`
  - `hmb::has_capability(domain: &str) -> bool`
- Minor additive operations append new `op_id` values within a domain; breaking changes bump the domain suffix (`/v2`) while keeping `/v1` handlers decoupled.

### 3.4 Standardized Error Model

```rust
#[derive(Debug, Clone, PartialEq, Eq, mod_api::Wire)]
pub enum HmbError {
    BridgeUnavailable,
    UnsupportedDomain,
    UnsupportedOp,
    PermissionDenied,
    WrongPhase,
    WrongSide,
    BudgetExceeded,
    WireDecode,
    ReentrancyBlocked,
    BackendUnavailable,
    EngineError(String),
}
```

---

## 4. Safety Invariants & Sandbox Policy

### 4.1 Compile-Time Side Safety (Host Witness)

Every `hmb-sdk` function enforces Horizon Golden Rule #4 at compile time by requiring the caller's active host reference:

- Read-only / shared queries take `&dyn Host`
- Server mutations take `&mut dyn ServerHost`
- Client operations take `&mut dyn ClientHost`

Because Horizon hosts exist strictly inside hook dispatch and `Host` cannot be upcast/converted to `ServerHost` or `ClientHost`, mod threads and wrong-side calls fail to compile.

### 4.2 Host-Side `LoadAccess` Validation

Every bridged operation declares its required `LoadAccess` tier (`Metadata`, `ClientSetup`, `PublishedResources`, or `WorldOnly`) in `hmb-protocol`. In keeping with Horizon's WASM rules, **the host validates the active phase before executing an operation** and returns `HmbError::WrongPhase` on violation; the guest never trusts its own phase state.

### 4.3 Wasmtime Store-Lending & Re-Entrancy Guard

While a WASM dependency group is executing an `"hmb"` host import, its Wasmtime `Store` is borrowed by the host:

- **Invariant:** `hmb-native` **must never** synchronously call back into the same WASM dependency group while inside `hmb_call`.
- Host-to-guest events or callbacks triggered by a bridged operation are queued and dispatched at the next safe hook/frame/tick boundary (or fail immediately with `HmbError::ReentrancyBlocked` if synchronous re-entry is attempted).

### 4.4 Stale Handles, Deferred Effects & `dispatch_failures`

- **Handles:** Epoch/generation handles (`EntityRef`, `LevelRef`, `BlockEntityRef`, `ChunkRef`, `MenuRef`) are re-resolved on every host call; stale handles return `None` / `false` / `HmbError::BackendUnavailable`, never panicking or dereferencing raw pointers.
- **Transactions & Deferred Effects:** Operations invoked inside `mod_api::run_transaction` follow Horizon journal rules; deferred side effects (end-of-tick level load/unload, payload flush after root commit, non-rollback `set_changed` notifications) are documented explicitly per operation.
- **Failure Fence:** On transport/decode failure, `hmb-native` respects Horizon's `dispatch_failures` contract so partial or failed guest responses are never committed as accepted host state.

### 4.5 Hard Resource Limits

HMB enforces limits aligned with Horizon's runtime caps:

| Resource | Cap / Rule | Source Alignment |
|---|---|---|
| Single `Wire` message (request or reply) | `1 MiB` | Horizon payload / recipe wire cap |
| `Wire` structural recursion depth | `32` (`512` for `Text` / `Tag`) | `vocab/src/wire/mod.rs` |
| Guest call execution budget | `30,000 ms` total per dispatch | `horizon-mod-runtime` |
| WASM dependency group linear memory | `256 MiB` shared budget | `GROUP_BUDGET_BYTES` |
| Command output capture | `256` lines × `4096` bytes | `ServicesServerHost::commands()` |
| Mojang profile lookups | `60` requests / minute | `ServicesServerHost::profiles()` |
| Client `instance_groups` | `16,384` copies/group, `65,536`/mod | `ServicesClientHost::instance_groups()` |
| Runtime level ops (`open`/`unload`/`delete`) | `64` per tick (applied end of tick) | `ServicesServerHost::runtime_levels()` |
| Audio PCM ring-buffer frames *(optional)* | `48 kHz` mono, `20 ms` (`960` `i16` samples / ~`1.9 KB`), bounded `<= 250 ms` (`12` frames) per stream | `hmb:audio.*` real-time buffer cap |
| Scoped UDP datagrams *(optional)* | `<= 1,400 B` MTU-safe payload, strict per-mod packet/byte rate cap, pinned to active server IP | `hmb:net.udp/v1` sandbox cap |

### 4.6 Permission / Capability Gate

Exposing services like `commands::run_command`, `runtime_levels::delete`, microphone capture, or UDP sockets unconditionally to every `mod.wasm` would bypass user and server-admin expectations. `hmb-native` therefore gates privileged domains behind an allowlist policy:

1. **Mod Declaration:** Mods declare requested HMB capabilities in their mod metadata/config.
2. **Host Policy (`config/hmb-permissions.toml`):** Server/client administrators and users explicitly allow or deny privileged capabilities per `mod_id` (safe read-only domains like `services.client/v1` session queries or `services.server/v1` read-only `players`/`levels` lookups can default-allow; `commands::run`, `runtime_levels::delete`, `profiles::resolve`, `hmb:audio.mic/v1`, and `hmb:net.udp/v1` are strictly **default-deny** unless explicit user/host consent is granted).
3. Unauthorized calls return `HmbError::PermissionDenied` without terminating the game.

### 4.7 Session Lifecycle & Multi-Server Isolation

Because Horizon runs `hmb-native` independently on each side, client-only HMB mods continue working normally when the player joins a server without HMB (vanilla, Paper, or unmodded Horizon), and server-only HMB mods do not require HMB on connecting clients (unless the mod itself registers mandatory client-bound payloads under Horizon rules).

To prevent cross-server state leaks, stale GPU/audio handles, or fair-play policy drift when switching servers or proxies:

- **Monotonic `session_epoch: u64`:** Every client server-connection session receives a unique `session_epoch`. All stateful client resources (`instance_groups` handles, `hmb:ext.*` modifiers, active audio capture/playback streams, server-pinned UDP bindings, and server-negotiated policies) are tagged with `session_epoch`; stale-epoch calls fail safely rather than touching a new server's state.
- **Deterministic Teardown Hooks (aligned with Horizon `13-hooks-full.md`):**
  - `hook:client_disconnecting` and `hook:client_player_logging_out`: drop all session-scoped handles, stop and release microphone/playback OS audio streams, close server-pinned UDP sockets, and reset transient client modifiers and fair-play overrides.
  - `hook:client_level_unload`: clear dimension/world-scoped render and entity caches without prematurely tearing down the network session across dimension changes.
  - `hook:client_player_logging_in`: advance `session_epoch` and initialize clean defaults (covering both direct joins and Velocity/BungeeCord proxy server transfers).
- **Optional Server Fair-Play Policy Handshake:** A server running HMB may send an optional versioned Configuration/Play policy payload narrowing or disabling selected client-side HMB capabilities for that `session_epoch` only. Servers without HMB omit this payload, so client joins to vanilla or third-party servers are never rejected.

---

## 5. Phased Domain API Roadmap (Style B)

### 5.1 v0.1 (MVP) — Transport Core & Horizon `#[service]` Bridge

- **`hmb:core/v1`**: Handshake, `protocol_version()`, `has_capability()`, `capabilities()` list.
- **`hmb:services.server/v1`**:
  - `players`: lookup online players, `acting_player`, `player_by_name`.
  - `levels`: `list_levels` (`Vec<LevelRef>`).
  - `messages`: `text_allowed`, safe broadcast helpers.
  - `commands` *(privileged, permission-gated)*: `run_command`, `run_command_with_output`, `feedback`.
  - `tags`: bridged `tags()` service queries (`TagsHost`).
  - `profiles` & `runtime_levels` *(privileged opt-in)*: rate-limited async profile queries & end-of-tick level lifecycle operations.
- **`hmb:services.client/v1`**:
  - `client_session`: read-only session metadata (language, latency, tab list, frame stats, server info).
  - `render_assets`: read-only queries for model / render pipeline / animation metadata.
  - `instance_groups`: managed batched render instance groups within Horizon's `16,384` / `65,536` limits.

#### Illustrative Example (`mod.wasm` Consumer — Draft Pending `surface.json` Verification)

> **Note:** The `hmb_sdk::services` functions below are illustrative draft signatures demonstrating Style B ergonomics (`Host` witness + `HmbError`); exact Horizon parameter/return types will be aligned against `$SDK/surface.json`.

```rust
use mod_api::{self, Hooks, PlayerLoggedInEvent, ServerHost, Text};

#[derive(Default)]
struct WelcomeStatsMod;

#[mod_api::horizon_mod]
impl Hooks for WelcomeStatsMod {
    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        // Check capability dynamically; degrade gracefully if hmb-native is absent
        if hmb_sdk::has_capability("hmb:services.server/v1") {
            if let Ok(levels) = hmb_sdk::services::server::list_levels(host) {
                let msg = format!(
                    "Welcome, {}! Active dimensions: {}",
                    event.name,
                    levels.len()
                );
                if let Some(player) = host.player(event.player) {
                    let _ = player.tell(host, Text::literal(msg));
                }
            }
        }
    }
}
```

### 5.2 v0.2 — `EntityPart` Bridge (`hmb:entity_part/v1`)

- Support safe non-hot-path `EntityPart` callbacks via registration + dispatch: `spawn_cluster_size`, `is_shearable`, `on_sheared`, and rate-budgeted `general_entity_tick`.
- Support declarative AI goal/behavior presets (`GoalSpec` / `BehaviorSpec` encoded via `Wire` and instantiated natively by `hmb-native`) rather than per-tick closure FFI calls.

### 5.3 v0.3+ — Curated Engine Mixin Extensions (`hmb:ext.*`)

- Expose selected capabilities from `horizon-mixins`, `internals.json`, `loops.json`, and `#[replaceable]` targets requested by real ecosystem mods (e.g., `hmb:ext.camera/v1`, `hmb:ext.hud_layers/v1`) using composable modifiers/layers.
- **Mandatory Zero-Cost Fast-Path:** Every native mixin shim placed on a hot engine function **must** guard entry with an `AtomicBool` flag/bitset before acquiring locks or serializing arguments:
  ```rust
  if !HMB_HOOK_ACTIVE[HOOK_ID].load(std::sync::atomic::Ordering::Relaxed) {
      return;
  }
  ```

### 5.4 Optional Hardware I/O & Voice Chat Domains (`hmb:audio.*`, `hmb:net.udp/v1`)

To keep the core `hmb-native` distribution minimal for users who do not need hardware voice chat, audio I/O and scoped UDP transport are packaged as optional modular crates/features:

- **Capabilities:**
  - `hmb:audio.mic/v1`: sanitized capture device enumeration (opaque device IDs + display labels), open/close capture stream, and batched `poll_mic_frames(host, stream, ...)`.
  - `hmb:audio.playback/v1`: open/close playback streams and batched `push_playback_pcm(host, stream, pcm, spatial_3d)` backed by a native jitter buffer and 3D positional attenuation/panning (via `cpal` or Horizon's native audio engine).
  - `hmb:audio.opus/v1` *(optional native codec helper)*: `opus_encode` / `opus_decode` executed with native SIMD to offload CPU from WASM while still allowing WASM mods to inspect or transform raw PCM (noise gate, voice filters, DSP) before encoding or after decoding.
  - `hmb:net.udp/v1` *(optional low-latency voice transport)*: alternative to Horizon's built-in TCP `PayloadCodec`. **Strict destination pin:** WASM cannot specify arbitrary IP addresses; sockets are bound/connected strictly to the active game server's remote IP + a port advertised by the server during session handshake, subject to MTU (`<= 1,400 B`) and per-mod bandwidth caps.
- **Threading & Ring-Buffer Architecture:**
  Real-time OS audio callbacks run exclusively on a dedicated native background thread in `hmb-native` and never block or call directly into Wasmtime. Capture and playback exchange **48 kHz mono, 20 ms frames (`960` `i16` samples ≈ `1.9 KB`)** through bounded lock-free ring buffers (`<= 250 ms` / `12` frames), while single-threaded `mod.wasm` polls/pushes frames in small batches on client tick/frame hooks.
- **3-Layer Microphone Privacy & Security Gate:**
  1. *Default-Deny + Explicit User Consent:* `hmb:audio.mic/v1` is blocked by default and requires explicit per-`mod_id` approval in client HMB permissions / consent UI.
  2. *Host-Owned Indicator & Hardware Kill-Switch:* `hmb-native` owns the capture stream lifecycle, exposes a host-level mute/kill-switch keybind, and renders/reports an unforgeable active-mic status indicator that WASM mods cannot hide or spoof.
  3. *Automatic Release on Teardown:* Capture and playback streams are immediately closed and OS audio devices released on `client_disconnecting`, `client_player_logging_out`, or client shutdown.

---

## 6. Testing Strategy

Testing is structured so core crates can be developed and verified cleanly even before full Horizon engine binaries are linked:

1. **`hmb-protocol` Unit & Golden Tests:**
   - `mod_api::Wire` layout hash stability and golden-byte round-trip tests (matching `vocab/src/wire/wire_layout_tests.rs`).
   - Depth-limit (`32` / `512`) and `1 MiB` payload rejection tests.
2. **`hmb-sdk` Host-Witness & Mock Transport Tests:**
   - Unit tests running over an in-memory `MockTransport` paired with `mod_api::testing::with_mods` and `FakeHost` (`impl_*_areas!`).
   - Rust `compile_fail` doctests proving `&dyn Host` cannot invoke `&mut dyn ServerHost` or `&mut dyn ClientHost` HMB calls, and HMB handles/witnesses cannot be sent across mod-spawned threads.
3. **`hmb-native` Integration & Sandbox Tests (Once Upstream Is Available):**
   - Phase refusal (`WrongPhase` across `Packages`, `Registration`, `Setup`, `Config`, `World`).
   - Store-lending re-entrancy rejection (`ReentrancyBlocked`).
   - Permission policy allow/deny matrix and `dispatch_failures` fence verification inside live `horizon_mod_wasm`.
   - `session_epoch` invalidation and resource teardown across simulated server switches (`client_disconnecting` / `client_player_logging_in`).
   - Lock-free audio ring-buffer overrun/underrun behavior, microphone default-deny consent gate, and `hmb:net.udp/v1` rejection of foreign or LAN IP addresses.

---

## 7. Open Upstream Checklist

Before implementing `hmb-native` and finalizing `hmb-protocol` transport bindings, the following items must be inspected directly against `horizon-rust` source / `$SDK`:

1. ~~**`mod_points` / `POINTS` Interop**~~ — RESOLVED (dead): `horizon-mod-points` is an empty crate upstream since the injection points were removed (#19576); `points.json` ships `"points": []`. Do not build on it.
2. **`horizon_mod_wasm` Wasmtime `Linker` Hook:** BLOCKED on `11cd4438` — `WasmMod::instantiate` is `pub(crate)` with no `#[replaceable]` marker, so a mixin there is refused. Revisit when upstream marks the seam replaceable (or ships a sanctioned extension point); the linker wiring itself is `Group::link_cached_with` in `horizon-mod-wasm/src/runtime.rs` (guest imports use module `"horizon"` only).
3. **`horizon-mod.toml` Mixed-Target Dependencies:** Confirm how Horizon's dependency resolver handles a `mod.wasm` mod declaring an optional or required dependency on a native mod (`hmb-native`) without triggering `dylink.0` linear-memory group validation errors.
4. **Authoritative `surface.json` Signatures:** Extract exact signatures, constraints, and error types for `ServicesServerHost`, `ServicesClientHost`, `tags()`, and `EntityPart` from `$SDK/surface.json`.
5. **Client Audio Engine & Remote Server Endpoint Access:** Inspect Horizon client `effects` / audio engine internals (for native 3D spatial voice playback integration vs standalone `cpal` output) and `client_session` remote server address access (for `hmb:net.udp/v1` server-IP pinning).
