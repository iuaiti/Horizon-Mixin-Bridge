# HMB — Complete Usage Guide

> **Horizon Mixin Bridge (HMB)** — a bridge that brings Horizon's native
> capabilities (mixins, host services, and areas only native code can
> reach) to WASM mods through a stable, versioned, semantic API
> (Style B). This document is the complete usage guide for the current
> **v0.1**: downloading and installing, building, running checks,
> using HMB from code, and fixing common errors.

This document describes the v0.1 code at commit
`69d9e4bf1170806b9333d0f47d75002c0f44ea9e` on branch `main` of
`iuaiti/Horizon-Mixin-Bridge`.

---

## Contents

1. [What HMB is and is not](#1-what-hmb-is-and-is-not)
2. [v0.1 status — what works and what does not](#2-v01-status--what-works-and-what-does-not)
3. [Requirements](#3-requirements)
4. [Repository layout](#4-repository-layout)
5. [Downloading the .hmod file](#5-downloading-the-hmod-file)
6. [Installing into the Horizon launcher](#6-installing-into-the-horizon-launcher)
7. [Building manually with scripts](#7-building-manually-with-scripts)
8. [Running checks](#8-running-checks)
9. [CI / Verify / Release workflows](#9-ci--verify--release-workflows)
10. [Using HMB in code](#10-using-hmb-in-code)
11. [Wire protocol and domains/ops](#11-wire-protocol-and-domainsops)
12. [Common errors and fixes](#12-common-errors-and-fixes)
13. [FAQ](#13-faq)
14. [Related documents](#14-related-documents)

---

## 1. What HMB is and is not

### 1.1 What HMB is

HMB is a Horizon **native mod** (package name `mod-hmb`, id `hmb`)
that sits between two worlds:

- **The native side:** engine hooks/mixins that only native code can
  install.
- **The WASM side:** sandboxed WASM mods, which can only call what
  `mod_api` exposes to WASM.

Instead of making each WASM mod poke at individual engine hook points
(Style A — fragile: an engine change breaks everything at once), HMB
exposes a stable **semantic** API organized by domain (Style B):

```text
hmb:core/v1            — handshake, capability checks, domain listing
hmb:services.server/v1 — server-side host services
hmb:services.client/v1 — client-side host services
hmb:entity_part/v1     — EntityPart (planned for v0.2)
hmb:audio.* / net.udp  — mic/playback/UDP (SPEC only, not implemented)
```

Each domain carries its own version in its path (`/v1`), so when
Horizon changes engine internals only `hmb-native` needs updating;
WASM mod code keeps the same API surface.

### 1.2 What HMB is not

- **Not** another WASM runtime. HMB does not replace Horizon's
  Wasmtime; it is a native mod in front of the native side.
- **Not** a replacement for `mod_api`. Whatever `mod_api` already
  exposes to WASM (hooks, epoch-tagged `Copy` handles, `Wire`,
  `PayloadCodec`, …) should be used directly, without HMB.
- **Not** open access to native functions. Every call goes through
  defined domains/ops and a permission policy that denies dangerous
  operations by default (see section 10.4).
- **Not** a prebuilt engine. The `.hmod` file contains only mod
  source; the launcher compiles it on the user's machine against the
  fetched SDK (see section 6).

---

## 2. v0.1 status — what works and what does not

This table is the current truth of the repository, not marketing.
Every "verified" claim points at a green GitHub Actions run.

| Area | Status |
|---|---|
| `hmb-protocol` (standalone crate) | Done — compiles and tests standalone; for WASM authors |
| `hmb-sdk` (standalone crate) | Done — compiles and tests standalone |
| `hmb-native` / `mod-hmb` | Done — standalone launcher mod; vendored `protocol.rs` + `sdk.rs`; unconditional Hooks; single dependency `horizon-mod-api` at `.horizon/sdk/api/...` |
| Mixin `tick_head` (HEAD on `tick_block_entities`) | Verified by `horizon-mixins` plan/apply on Actions (launcher-style patch workspace) |
| Compiling `mod-hmb` in the fetched-SDK layout | Verified with `tools/sdk_api_source.py build` + `cargo test` on Actions |
| WASM → native transport (`hmb_call`) | **Not connected** — the Wasmtime instantiation point (`WasmMod::instantiate`) is `pub(crate)` with no `#[replaceable]` marker, so a mixin there is refused. Upstream limitation, see SPEC section 3.2 |
| Domain `hmb:entity_part/v1` | Constants only; API planned for v0.2 |
| Domains `hmb:audio.*`, `hmb:net.udp/v1` | Described in SPEC section 5.4 only, not implemented |

Practical consequences to understand before using HMB:

1. You **can install and build** `mod-hmb` in the launcher (this is
   the part that was fixed — the old
   `workspace source is refused` error is gone).
2. You **cannot yet call** from a WASM mod into native code through
   `hmb_call`, because the upstream seam is not open. The guest-side
   SDK is finished and tested with a fake transport; when upstream
   allows `#[replaceable]` at the Wasmtime instantiation point,
   connecting an `hmb` namespace to the linker will light up every
   domain without changing the API.
3. The `tick_head` mixin only proves the native-route structure
   (a HEAD observation at `tick_block_entities` entry); it is not an
   end-user feature.

---

## 3. Requirements

### 3.1 To install and run in the Horizon launcher (end users)

- Horizon launcher with a game build matching these pins:
  - game `26.3`
  - Horizon revision `11cd4438f756aa5ed1fb90802dfde0cf7a9e38be`
  - horizon-mixins revision `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`
- No manual Rust install needed: the launcher uses its bundled
  toolchain (Rust 1.99.1) when you press Build.

### 3.2 To clone the repo and run structural checks (no native build)

- Python 3.11 or newer (standard library only).
- `git`/`cargo` are not required on your machine just to run the
  Python structural checks; the `cargo test` step needs Rust like
  any normal Rust workspace.

### 3.3 To run full verification on GitHub Actions

- A GitHub account that can push to your fork/repository.
- All heavy build steps (fetching pinned Horizon/mixins sources,
  building the `horizon-mixins` tool, generating the SDK layout,
  compiling the mod) run on GitHub runners — not on your machine.

---

## 4. Repository layout

```text
Horizon-Mixin-Bridge/
├── Cargo.toml                  # root workspace: ONLY hmb-protocol + hmb-sdk
├── SPEC.md                     # full architecture specification (read this for the design)
├── README.md                   # short overview
├── docs/
│   └── USAGE.md                # this document
├── crates/
│   ├── hmb-protocol/           # wire schema, domain/op IDs, limits, HmbError (0 dependencies)
│   │   └── src/lib.rs
│   ├── hmb-sdk/                # guest/WASM-side API: Transport trait + helpers
│   │   └── src/lib.rs
│   └── hmb-native/             # standalone launcher mod — this is what gets packed into .hmod
│       ├── Cargo.toml          # name = "mod-hmb", sole dependency horizon-mod-api
│       ├── horizon-mod.toml    # mod manifest: id "hmb", horizon/mixins pins, 1 mixin row
│       └── src/
│           ├── lib.rs          # PermissionPolicy, HmbNative dispatch, HmbHooks
│           ├── protocol.rs     # vendored copy of hmb-protocol (so the launcher accepts it)
│           ├── sdk.rs          # vendored copy of hmb-sdk
│           └── mixins/
│               └── tick_head.rs  # helper for the tick_head HEAD mixin
├── scripts/
│   ├── check.py                # runs all Python structural checks
│   └── pack_hmod.py            # packs crates/hmb-native into a .hmod
├── tests/
│   ├── test_structure.py       # crate/manifest/workflow structure
│   ├── test_spec_consistency.py  # SPEC vs constants in code
│   └── test_hmod_pack.py       # .hmod contents + manifest + pins
└── .github/workflows/
    ├── ci.yml                  # push/PR: checks + cargo test + pack .hmod
    ├── verify.yml              # push/PR/dispatch: verification against pinned SDK/mixins
    └── release.yml             # tag v*: release build + GitHub Release with .hmod
```

The key structural point: `hmb-native` is **intentionally outside**
the root workspace. The launcher refuses any `workspace = true`
dependency (`workspace source is refused`), so a native mod must be a
standalone crate that declares its own version/edition/license and
depends only on the fetched SDK at
`.horizon/sdk/api/crates/horizon-mod-api`. The protocol and SDK
surface are vendored into `src/vendored/protocol.rs` and `src/vendored/sdk.rs` so the
mod is self-contained; the standalone root crates remain for WASM
mod authors.

---

## 5. Downloading the .hmod file

Pick one of three ways:

### 5.1 From a GitHub Actions artifact (the usual way)

1. Open the **Actions** tab of `iuaiti/Horizon-Mixin-Bridge`.
2. Pick the newest green **CI** run on branch `main`.
3. Scroll to **Artifacts** and download `hmb-hmod-<sha>`.
4. Unzip the download — inside it is `hmb.hmod` (that file is what
   goes into the launcher).

### 5.2 From a GitHub Release

1. Open the repository's **Releases** page.
2. Pick the newest `v*` release (once a tag exists).
3. Download the attached `hmb.hmod` file.

### 5.3 Pack it yourself with the script (see section 7)

Run `python3 scripts/pack_hmod.py` in the repo root; the output is
`target/horizon-mod/hmb.hmod`.

> Note: a `.hmod` is a ZIP file with `horizon-mod.toml` at its root.
> You do not need to unzip it before installing — the launcher reads
> it directly. Unzipping is only for inspecting the contents.

The current `.hmod` contains exactly these 6 files:

```text
horizon-mod.toml
Cargo.toml
src/lib.rs
src/mixins/tick_head.rs
src/vendored/protocol.rs
src/vendored/sdk.rs
```

---

## 6. Installing into the Horizon launcher

1. Open the Horizon launcher and go to **Mods** (Installed mods).
2. If you installed an older HMB build, remove it first so the
   launcher cannot rebuild a stale folder that still has workspace
   dependencies.
3. Install the downloaded `hmb.hmod` file (the launcher's install-mod
   action).
4. Open the `hmb` mod details and press **Build**.
5. The launcher will:
   - validate the mod's `Cargo.toml`,
   - fetch/supply the SDK into `.horizon/sdk/api/` per the pins in
     `horizon-mod.toml`,
   - compile `mod-hmb` with Horizon's rustc and apply the mixin row.
6. A Build that no longer shows red means the install succeeded.

If Build still fails, open `Show log` in the launcher, copy the exact
error text into an issue — and check section 12 before concluding it
is a new error.

---

## 7. Building manually with scripts

In the repository root:

```bash
# Structural checks + all Python tests
python3 scripts/check.py

# Pack the .hmod from crates/hmb-native/
python3 scripts/pack_hmod.py
# → target/horizon-mod/hmb.hmod

# Pack to a custom path
python3 scripts/pack_hmod.py --out /path/to/hmb.hmod

# Pack from a different mod folder (useful for experiments)
python3 scripts/pack_hmod.py --mod-dir crates/hmb-native --out target/horizon-mod/hmb.hmod
```

`pack_hmod.py` uses only the Python standard library and needs no
network. Its file selection mirrors upstream
`horizon-mod-package` rules: the manifest first,
`Cargo.toml`/`Cargo.lock`/`build.rs` when present,
`src/**/*.rs|toml`, and root `README*`/`LICENSE*`-style files;
`.git`, `target`, and `.horizon` folders are skipped. It writes via
`.hmod.partial` and then renames, so a pack that fails midway does
not corrupt the previous .hmod.

Cargo checks for the two standalone root crates:

```bash
cargo test --workspace
cargo build --workspace
```

Note: these two commands do **not** compile `hmb-native` (it is
outside the workspace). To really compile `hmb-native` you need the
fetched-SDK layout — the standard way is to let the Verify workflow
do it on Actions (section 9), or fetch the SDK into
`.horizon/sdk/api/` inside `crates/hmb-native/` and run
`cargo test` there.

---

## 8. Running checks

### 8.1 Structural checks (fast, no network or Rust toolchain needed)

```bash
python3 scripts/check.py
```

This validates that the root `Cargo.toml` parses and every member
exists, then runs three unittest suites:

| Suite | What it checks |
|---|---|
| `tests/test_structure.py` | Crate layout, the standalone `mod-hmb` manifest (literal version/edition/license, no `.workspace`, no `[features]`, no `build.rs`, exactly one SDK dependency), key strings in the workflows |
| `tests/test_spec_consistency.py` | `SPEC.md` still mentions the core concepts (`session_epoch`, audio/udp domains, `AtomicBool`, …) and protocol constants match the roadmap |
| `tests/test_hmod_pack.py` | Packing yields exactly the expected file set, manifest `id`/`api`/`capabilities`, both revision pins, correct action versions in workflows |

The final line must read `OVERALL: PASS`.

### 8.2 Rust checks for the two root crates

```bash
cargo test --workspace
cargo build --workspace
```

The real coverage of these commands is `hmb-protocol` and
`hmb-sdk`. The `--workspace` name easily misleads people into
thinking `hmb-native` was tested too — it was not, because
`hmb-native` is outside the workspace by design (section 4).

### 8.3 Full verification (GitHub Actions only)

Push to `main` (or manually run the **Verify pinned SDK** workflow)
so the runner:

1. Fetches the pinned Horizon and horizon-mixins sources from GitLab.
2. Builds the `horizon-mixins` tool from the pinned source.
3. Builds a launcher-style patch workspace and runs `plan` +
   `apply` for the `tick_head` mixin, then `cargo check` on the
   applied result.
4. Generates the fetched-SDK layout with Horizon's own
   `tools/sdk_api_source.py build` and runs `cargo test` for
   `mod-hmb` in that layout.

This is real compile evidence against the real SDK — see the newest
runs in the repository's Actions tab.

---

## 9. CI / Verify / Release workflows

All three workflows use Node 24 action versions
(`actions/checkout@v7`, `actions/setup-python@v7`,
`actions/upload-artifact@v7`) so they stay clear of Node 20
deprecation warnings.

### 9.1 CI (`.github/workflows/ci.yml`)

Triggers: every push and pull request.

1. Checkout the repo.
2. Install the default Rust toolchain.
3. Install Python 3.11.
4. `python3 scripts/check.py`
5. `cargo test --workspace` (protocol + sdk)
6. `cargo build --workspace`
7. `python3 scripts/pack_hmod.py`
8. Upload artifact `hmb-hmod-<sha>` containing `hmb.hmod` — download
   this artifact to install into the launcher (section 5.1).

### 9.2 Verify (`.github/workflows/verify.yml`)

Triggers: push, pull request, and manual dispatch
(`workflow_dispatch`).

Steps in order: checkout → install Rust **1.99.1 exactly** → fetch
Horizon `11cd4438…` from GitLab → fetch horizon-mixins
`e59da909…` from GitLab → build the `horizon-mixins` tool → build
the retargeted patch workspace + bundle → `horizon-mixins plan` →
`horizon-mixins apply` → `cargo check` the patch workspace →
generate the `.horizon/sdk/api` layout with
`sdk_api_source.py build` and `cargo test` `mod-hmb` in that layout
→ upload artifact `hmb-verify-<sha>`.

Two technical details worth knowing about this workflow:

- A raw GitLab checkout contains a symlink
  (`CLAUDE.md → AGENTS.md`); the `horizon-mixins` tool refuses staged
  inputs containing symlinks, so the workflow dereferences every
  symlink before running the tool.
- The real launcher runs `horizon-mixins` on a copy produced by
  `api_gen::patch::generate` (which drops attributes such as
  `#[horizon_loop]`), not on the raw source. The Verify workflow
  reproduces that path with a minimal patch workspace containing the
  one `tick_block_entities` target — so the plan/apply result is
  real, but it is not proof of running the full `generate()` over the
  original index.

### 9.3 Release (`.github/workflows/release.yml`)

Triggers: pushing a `v*` tag, or manual dispatch.

1. Run the Python checks like CI.
2. `cargo test --workspace`, `cargo build --workspace --release`.
3. Pack `hmb.hmod`, upload artifact `hmb-hmod-<tag>`.
4. When triggered from a tag: create a GitHub Release with
   `hmb.hmod` attached (via `softprops/action-gh-release@v2`).

### 9.4 Re-running a workflow

Open the Actions tab → pick the workflow → **Run workflow** (for
Verify and Release). For CI, just push a new commit to the branch.

---

## 10. Using HMB in code

This section is for mod authors. Depending on your role you will use
different parts of it.

### 10.1 Writing a WASM mod that consumes the bridge (the main path)

Mandatory rule: **check the capability first and degrade
gracefully**. Your mod must behave normally when the user has not
installed `hmb-native`.

Basic operations from `hmb-sdk`:

```rust
use hmb_sdk::{capabilities, has_capability, is_available, protocol_version};

// Cheapest probe: does the bridge answer at all?
let up: bool = is_available(&transport);

// Is a specific HMB domain present?
let has: bool = has_capability(&transport, "hmb:services.server/v1");

// List every domain the bridge exposes
let domains: Vec<String> = capabilities(&transport)?;

// Protocol version (currently 1)
let v: u32 = protocol_version(&transport)?;
```

Here `transport` is any object implementing the `Transport` trait
(`fn call(&self, domain: &str, op: u32, payload: &[u8]) -> Result<Vec<u8>>`).
In v0.1 the production transport into Wasmtime's `hmb` namespace is
**not open upstream** (section 2), so for experimentation implement
`Transport` with a fake in tests — exactly as `hmb-sdk`'s own tests
do — and shape your code so swapping in the real transport later
means replacing one object, not rewriting logic.

Draft example (exact `#[service]` signatures pending verification
against the pinned SDK's `surface.json`):

```rust
use mod_api::{Hooks, PlayerLoggedInEvent, ServerHost, Text};

#[derive(Default)]
struct WelcomeStatsMod;

#[mod_api::horizon_mod]
impl Hooks for WelcomeStatsMod {
    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        // Graceful degradation when hmb-native is absent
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

Guest-side functions currently provided by `hmb-sdk`:

| Function | Domain/op | Notes |
|---|---|---|
| `protocol_version(&t)` | `hmb:core/v1` op 1 | Returns the protocol version |
| `protocol_version_with_host(&t, host)` | as above | Variant with a read-only witness |
| `is_available(&t)` | as above | `false` when the bridge is absent or erroring |
| `has_capability(&t, domain)` | `hmb:core/v1` op 2 | Payload is the encoded domain string |
| `capabilities(&t)` | `hmb:core/v1` op 3 | Domain list as `Vec<String>` |
| `services::server::list_levels(&t, host)` | `hmb:services.server/v1` op 1 | Counts loaded levels; needs the server witness |
| `services::client::instance_groups(&t, host)` | `hmb:services.client/v1` op 1 | Counts instance groups; needs the client witness |

### 10.2 Side safety (host witnesses)

The SDK uses empty witness traits so "called from the wrong side"
becomes a compile error instead of a runtime error:

- `ReadHost` — read-only / shared host.
- `ServerHostWitness` — required for server-side operations.
- `ClientHostWitness` — required for client-side operations.

Whichever side a function needs, its signature demands exactly that
witness. These are temporary markers: once the SDK is fully vendored
they will be replaced by the real host types (`&dyn Host`,
`&mut dyn ServerHost`, `&mut dyn ClientHost`) while keeping the same
signature discipline.

### 10.3 Inside `hmb-native` (the native mod side)

Main components in `crates/hmb-native/src/lib.rs`:

- `PermissionPolicy` — the set of granted permissions; dangerous
  operations are denied by default (10.4).
- `capability::*` — domain constants allowed by default.
- `HmbNative` — the dispatcher: takes `(domain, op, payload)`,
  checks budget → domain → permission → op in that order, and only
  then hands off to the backend. Implements
  `crate::sdk::Transport` right inside the native mod.
- `EngineBackend` — backend stub; anything that would touch the real
  engine returns `BackendUnavailable` until the upstream seam is
  connected.
- `HmbHooks` — the `hmb` mod's `Hooks`: tracks the session lifecycle
  (`session_epoch` advances on `client_player_logging_in`; the
  logout/unload hooks are deliberate no-ops). Hooks are
  **unconditional** because the launcher's prebuilt route refuses
  mods with a non-empty `[features]` table — the old feature-gated
  Hooks were part of why the mod did not build in the launcher.

Native dispatch implements the `core` ops for real (returns the
version, answers has-capability, lists domains, enforces payload
size limits). Op `LIST_LEVELS` and every other domain/op in v0.1
return explicit errors (`BackendUnavailable` or `UnsupportedOp`)
instead of pretending to succeed — so WASM mods degrade gracefully
rather than consuming fake empty data.

### 10.4 Default permission policy

Allowed by default: core reads, server/client service reads.
Denied by default:

- `commands.run` (run arbitrary commands)
- `runtime_levels.delete` (delete runtime levels)
- `audio.mic:stream` (open a microphone stream — audio domain is SPEC-only)
- `net.udp:send` (send arbitrary UDP — udp domain is SPEC-only)

Opening a dangerous permission requires granting it explicitly when
constructing `HmbNative`'s `PermissionPolicy`. This is deliberate: a
native bridge has mixin-level power, so the default must be safe.

### 10.5 Adding a new mixin (for contributors)

1. Add a `[[native.mixin]]` row to
   `crates/hmb-native/horizon-mod.toml` with `id`, `target`,
   `kind` (`HEAD`/`RETURN`/…), `helper`, and `bindings`.
2. Write the helper in a single file: **exactly one** bare private
   function, no inner doc comments (`//!…`), and the parameter name
   must match the binding name **exactly** (`game`, not `_game`).
   The `horizon-mixins` tool enforces both rules strictly.
3. Manually run the **Verify pinned SDK** workflow on Actions to see
   whether `plan`/`apply` pass — do not conclude from a local machine.
4. Remember that targets under the generated `game.*` modules come
   from `include!` over `OUT_DIR`; an indexer over the raw source may
   not see them. The launcher path (code-generated patch workspace)
   is the canonical one — the Verify workflow reproduces it.

---

## 11. Wire protocol and domains/ops

### 11.1 Codec

The current format is a standalone placeholder codec: little-endian,
self-delimiting, with a structural depth limit. When the SDK is fully
connected it will be replaced by Horizon's `mod_api::Wire` without
changing the domain/op contract.

Hard limits (`limits`):

| Constant | Value | Meaning |
|---|---|---|
| `MAX_WIRE_BYTES` | 1 MiB (1048576) | Maximum payload size |
| `MAX_DEPTH` | 32 | Maximum structural nesting depth |
| `AUDIO_FRAME_SAMPLES` | 960 | Audio samples per frame (48 kHz × 20 ms) — for SPEC 5.4 |
| `AUDIO_RING_FRAMES` | 12 | Ring-buffer frames (≤ 250 ms) — for SPEC 5.4 |
| `UDP_MAX_PAYLOAD` | 1400 bytes | Maximum UDP payload — for SPEC 5.4 |

Exceeding the size limit returns `BudgetExceeded`; trailing bytes
after decode return `WireDecode`.

### 11.2 Domains and ops

Domain constants (`hmb-protocol`, also vendored in the native mod):

| Domain | Constant | Defined ops |
|---|---|---|
| `hmb:core/v1` | `domain::CORE` | 1 = PROTOCOL_VERSION, 2 = HAS_CAPABILITY, 3 = CAPABILITIES |
| `hmb:services.server/v1` | `domain::SERVICES_SERVER` | 1 = LIST_LEVELS, 2 = RUN_COMMAND, 3 = RUN_COMMAND_WITH_OUTPUT, 4 = PROFILES_RESOLVE, 5 = RUNTIME_LEVEL_OPEN, 6 = RUNTIME_LEVEL_UNLOAD, 7 = RUNTIME_LEVEL_DELETE |
| `hmb:services.client/v1` | `domain::SERVICES_CLIENT` | 1 = INSTANCE_GROUPS, 2 = CLIENT_SESSION |
| `hmb:entity_part/v1` | `domain::ENTITY_PART` | no ops yet (v0.2 roadmap) |
| `hmb:audio.mic/v1` | `domain::AUDIO_MIC` | 1 = STREAM_OPEN, 2 = STREAM_FRAME, 3 = STREAM_CLOSE (SPEC 5.4) |
| `hmb:audio.playback/v1` | `domain::AUDIO_PLAYBACK` | shares the audio ops above |
| `hmb:audio.opus/v1` | `domain::AUDIO_OPUS` | shares the audio ops above |
| `hmb:net.udp/v1` | `domain::NET_UDP` | 1 = SEND, 2 = RECV (SPEC 5.4) |

`domain::ALL` holds all 8 domains for quick listing.

### 11.3 Error codes (`HmbError`)

| Variant | Display string | When you see it |
|---|---|---|
| `BridgeUnavailable` | `bridge unavailable` | No bridge, or a dead transport |
| `UnsupportedDomain` | `unsupported domain` | Unknown domain |
| `UnsupportedOp` | `unsupported op` | Op does not exist in that domain |
| `PermissionDenied` | `permission denied` | Missing permission in the policy |
| `WrongPhase` | `wrong phase` | Called during the wrong mod-load phase |
| `WrongSide` | `wrong side` | Called from the wrong server/client side |
| `BudgetExceeded` | `budget exceeded` | Size or depth limit exceeded |
| `WireDecode` | `wire decode error` | Corrupt payload or trailing bytes |
| `ReentrancyBlocked` | `reentrancy blocked` | Recursive call blocked |
| `BackendUnavailable` | `backend unavailable` | Engine backend not connected yet (v0.1) |
| `EngineError(msg)` | `engine error: <msg>` | Engine error with a message |

WASM mods should split these into two groups:
`BridgeUnavailable`/`BackendUnavailable` mean "degrade gracefully,
treat as if there is no bridge"; everything else is a real
payload/op error and should be handled or logged.

---

## 12. Common errors and fixes

### 12.1 `workspace source is refused; use crates.io with Cargo.lock`

Cause: the mod's `Cargo.toml` still has a dependency such as
`hmb-protocol.workspace = true` (or any `workspace`/`git`/
`registry` selector). The launcher only accepts crates.io
dependencies with a `Cargo.lock`, or a path to the fetched SDK.

Fix: use the newest `.hmod` from section 5 (it is a standalone
`mod-hmb` with a single dependency at
`.horizon/sdk/api/crates/horizon-mod-api`). If you pack from source
yourself, make sure `crates/hmb-native/Cargo.toml` contains no
`.workspace` string — the structural tests enforce this.

### 12.2 `Cargo.toml has no horizon-mod-api dependency`

Cause: the manifest is missing an unconditional `horizon-mod-api`
dependency in the `[dependencies]` table.

Fix: keep exactly
`horizon-mod-api = { path = ".horizon/sdk/api/crates/horizon-mod-api" }`.
Do not wrap it in a feature or target table — the launcher reads the
unconditional `[dependencies]` table.

### 12.3 Mod refused because of a non-empty `[features]` table

Cause: the launcher's prebuilt route refuses mods with
`[features]` or a build script, because the direct rustc path cannot
activate features.

Fix: `mod-hmb` has no `[features]` table and no `build.rs`; Hooks are
written unconditionally. Do not add feature gates around Hooks.

### 12.4 `E0405: cannot find trait ServerHostWitness/ClientHostWitness`

Cause: the `services::server`/`services::client` submodules in the
vendored copy use the witness traits without importing them (the
original `use super::super::*` does not become explicit imports when
vendored).

Fix: ensure `crates/hmb-native/src/vendored/sdk.rs` has
`use crate::sdk::{Transport, ServerHostWitness};` in
`services::server` and
`use crate::sdk::{Transport, ClientHostWitness};` in
`services::client`. Fixed in commit `9ba13a69` and later; if you hit
this, you are on an old vendored copy.

### 12.5 Warning `unused import: WireEncode`

Cause: the two services submodules imported `WireEncode` without
using it (decode only). Cleaned up in commit `69d9e4bf`. If you still
see it, you are on an old build — update to the latest `main`.

### 12.6 `E_INVALID_HELPER` / `E_INVALID_BINDING` when adding a mixin

Cause: the helper contains inner doc comments, more than one
function, or a parameter name that does not match the binding name.

Fix: the helper is exactly one bare private function; the parameter
name equals the binding name exactly (see 10.5). No `//!…` comments,
and do not rename `game` to `_game`.

### 12.7 `E_TARGET_NOT_FOUND` for targets under `game.*`

Cause: `game.*` modules are generated via `include!` from
`OUT_DIR`; the `horizon-mixins` indexer over the raw source cannot
see them; the `#[horizon_loop]` attribute would additionally be
rejected as an unsupported macro.

Fix: this is a known limitation of running the tool on raw source.
The launcher runs the tool on a code-generated patch-workspace copy
with that attribute dropped; the Verify workflow reproduces exactly
that path. Do not try to "fix" it by renaming targets in the raw
source.

### 12.8 `E_INVALID_PATH: symlinks are not supported in staged inputs`

Cause: a GitLab Horizon checkout contains symlinks (`CLAUDE.md` is a
relative link to `AGENTS.md`).

Fix: dereference every symlink in the staging tree before handing it
to the tool (the Verify workflow already does this). If you run the
tool manually, remember this step — and resolve relative symlinks
from their own directory, not from the current directory.

### 12.9 Local build reports missing `horizon-mod-api`

Cause: a standalone mod needs the SDK layout at
`.horizon/sdk/api/`, which is not in the repo (it is gitignored) and
only exists after the SDK is fetched.

Fix: let the launcher fetch it during Build, or use the Verify
workflow on Actions (which generates the layout with
`sdk_api_source.py`). Do not add a path dependency into a Horizon
source tree on your machine to the mod's `Cargo.toml` — the launcher
will refuse it.

### 12.10 `python3 scripts/check.py` reports FAIL

Read the output in order: workspace errors (missing members) first,
then each suite. Most real-world FAILs come from changing structure
(crate layout, manifest, file names in the `.hmod`) without updating
expectations in `tests/`. Code changes and test changes must land in
the same commit; never push with a red check.

---

## 13. FAQ

**Does HMB replace something like Fabric API?**
That is the design inspiration (Style B: a stable semantic API,
versioned per domain), but HMB is a bridge for Horizon, not a new
modloader. Horizon's `mod_api` remains the foundation; HMB only adds
the areas `mod_api` does not yet expose to WASM.

**In v0.1, can my WASM mod call into native code yet?**
No — the `hmb_call` transport is blocked at the upstream seam
(section 2). The protocol, guest SDK, and native dispatch are done
and tested; when upstream opens `#[replaceable]` at the Wasmtime
instantiation point, connecting means adding an `hmb` namespace to
the linker, with no API change.

**Why is `hmb-native` outside the root workspace?**
Because the launcher refuses `workspace = true` dependencies and
requires `horizon-mod-api` at the fixed fetched path. A
launcher-correct native mod is a standalone crate; shared surface is
vendored into the mod.

**Why no `horizon` feature gating Hooks like before?**
Because the launcher's prebuilt route refuses any mod with a
non-empty `[features]` table. Unconditional Hooks are what build in
the launcher; the trade-off is that `hmb-native` no longer compiles
with a plain `cargo test` when the SDK layout is missing — the
Verify workflow covers that.

**Does the `tick_head` mixin do anything for players?**
Not yet. It is a HEAD mixin observing entry to
`tick_block_entities`, there to prove the whole native route
(manifest → plan → apply → compile) is real. End-user features will
live in the domains above, per the SPEC roadmap.

**I want a new engine capability for WASM — how do I add it?**
In this order: (1) if it is already in `mod_api` for WASM, use it
directly; (2) if it is a host service area, it belongs to the v0.1
bridge once the seam opens; (3) `EntityPart` is v0.2; (4) custom
engine features go through the `hmb:ext.*` slots at v0.3+. Do not
add bare ops to `hmb:core/v1` — every capability is its own
versioned domain.

**Can I use the audio/UDP voice-chat design yet?**
It is currently design only (SPEC section 5.4: microphone denied by
default, 48 kHz mono, 20 ms frames, ring ≤ 250 ms, UDP ≤ 1400 bytes
pinned to the game server address). Constants exist in the protocol
to lock the design, but nothing is implemented yet.

---

## 14. Related documents

- `SPEC.md` — the architecture specification: topology, transport,
  error model, safety invariants, session lifecycle, domain roadmap.
- `README.md` — short overview and status table.
- `crates/hmb-native/horizon-mod.toml` — the mod's real manifest:
  pins, capabilities, and the mixin row with helper-contract notes.
- Upstream on GitLab: `horizon-rust/horizon` and
  `horizon-rust/horizon-mixins` at exactly the two pinned revisions
  (see section 3.1).
