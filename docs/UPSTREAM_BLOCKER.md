# Upstream blocker: WASM transport seam

Tracking issue for the v0.1 engine-wiring block (SPEC section 3.2).

## Blocked by
- `WasmMod::instantiate` is `pub(crate)` with no `#[replaceable]` marker on pinned Horizon `11cd4438f756aa5ed1fb90802dfde0cf7a9e38be`, so the `"hmb"` Wasmtime `Linker` namespace (Option B) cannot be mounted by a mixin, and `mod_points` (Option A) is dead upstream on this build.
- Exact `#[service]` signatures in `surface.json` are not yet re-verified against the pinned SDK.

## Unblock condition
Any one of:
1. Upstream marks the Wasmtime instantiation seam `#[replaceable]` (preferred), or
2. Upstream exposes a stable host-module registration point for mod-provided namespaces.

## The moment it unblocks
1. Re-verify `surface.json` signatures against the newly pinned SDK.
2. Add the `hmb` namespace mixin row in `crates/hmb-native/horizon-mod.toml`.
3. Turn `EngineBackend` from stub (`BackendUnavailable`) into the real host dispatch; keep `HmbNative::dispatch` and the permission policy unchanged.
4. Run the Verify workflow; update SPEC/USAGE/CHANGELOG status.

Until then, engine-backed ops fail explicitly and WASM mods must degrade gracefully (`BridgeUnavailable` / `BackendUnavailable`).
