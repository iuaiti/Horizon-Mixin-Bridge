# Horizon Mixin Bridge (HMB)

<p align="center">
  **Bringing native mixin capabilities to Horizon WASM mods.**
</p>

> [!IMPORTANT]
> **Horizon Mixin Bridge is coming soon.**
>
> This project is currently in the planning stage. Development has not officially started.

## What is HMB?

**Horizon Mixin Bridge (HMB)** is a planned native extension framework for [Horizon](https://github.com/horizon-rust).

Its goal is to bridge selected native mixin capabilities to sandboxed WASM mods, allowing them to access additional game hooks and functionality without requiring every mod to be compiled as a native mod.

## Why HMB?

Native mods can provide powerful capabilities, but distributing and maintaining native integrations can introduce additional build complexity.

HMB aims to simplify this process:

- **Native-powered hooks** – Expose selected native mixin capabilities to WASM.
- **WASM compatibility** – Keep mods in the existing Horizon WASM ecosystem.
- **Reduced build overhead** – Avoid rebuilding Horizon for every individual mod.
- **Sandbox awareness** – Preserve WASM isolation through controlled API access.
- **Shared infrastructure** – Allow multiple WASM mods to use a common native extension.

## Planned Architecture

```text
Horizon
   |
   +-- Native Mixin Integration
   |       |
   |       +-- HMB Native
   |               |
   |               +-- Hook Dispatcher
   |               +-- Native API
   |               +-- Permission System
   |
   +-- Existing WASM Runtime
           |
           +-- HMB SDK
           |
           +-- WASM Mods
```

*Architecture is preliminary and subject to change.*

## Development Status

| Component | Status |
|---|---|
| Architecture design | Planning |
| Native integration | Not started |
| WASM SDK | Not started |
| Hook dispatcher | Not started |
| Permission system | Not started |
| Hot reload | Planned |
| Public release | Not available |

## Roadmap

- [ ] Finalize architecture
- [ ] Develop native integration
- [ ] Implement initial WASM APIs
- [ ] Support basic mixin hooks
- [ ] Implement permission controls
- [ ] Begin experimental testing
- [ ] Release Beta

## Important

HMB is not intended to replace Horizon's existing native or WASM modding systems.

It is designed to complement them by making selected native capabilities accessible to WASM mods.

## License

This project is licensed under the [MIT License](LICENSE).

---

<p align="center">
  <strong>Coming Soon.</strong>
  <br>
  Built for the Horizon ecosystem.
</p>
