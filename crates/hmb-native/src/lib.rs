//! HMB v0.1 host-side native bridge (standalone `mod-hmb` launcher mod).
//!
//! The launcher refuses workspace path deps, so `hmb-protocol` and the
//! `hmb-sdk` transport surface are vendored as `crate::protocol` /
//! `crate::sdk` modules in this crate.
//!
//! Engine wiring is intentionally NOT faked: see `EngineBackend` TODO below.

#[path = "vendored/protocol.rs"]
pub mod protocol;
#[path = "vendored/sdk.rs"]
pub mod sdk;

use crate::protocol::{
    domain, limits, op, HmbError, Result, SessionEpoch, WireDecode, WireEncode,
};
use std::collections::HashSet;

/// Allowlist of `"mod_id:capability"` grants (SPEC §4.6).
/// Defaults: read-only core + `services.client` allowed; privileged
/// (`services.server` commands, `runtime_levels::delete`, `audio.mic`, `net.udp`)
/// default-deny unless an explicit grant string is present.
#[derive(Debug, Clone, Default)]
pub struct PermissionPolicy {
    pub grants: HashSet<String>,
}

pub mod capability {
    pub const CORE_READ: &str = "core:read";
    pub const SERVICES_CLIENT_READ: &str = "services.client:read";
    pub const SERVICES_SERVER_READ: &str = "services.server:read";
    pub const COMMANDS_RUN: &str = "services.server:commands.run";
    pub const RUNTIME_LEVEL_DELETE: &str = "services.server:runtime_levels.delete";
    pub const AUDIO_MIC: &str = "audio.mic:stream";
    pub const NET_UDP: &str = "net.udp:send";
    pub fn is_default_allowed(cap: &str) -> bool {
        matches!(cap, CORE_READ | SERVICES_CLIENT_READ | SERVICES_SERVER_READ)
    }
}

impl PermissionPolicy {
    pub fn new() -> Self { Self::default() }
    pub fn grant(&mut self, mod_id: &str, cap: &str) {
        self.grants.insert(format!("{mod_id}:{cap}"));
    }
    pub fn revoke(&mut self, mod_id: &str, cap: &str) {
        self.grants.remove(&format!("{mod_id}:{cap}"));
    }
    pub fn check(&self, mod_id: &str, cap: &str) -> bool {
        capability::is_default_allowed(cap) || self.grants.contains(&format!("{mod_id}:{cap}"))
    }
    pub fn require(&self, mod_id: &str, cap: &str) -> Result<()> {
        if self.check(mod_id, cap) { Ok(()) } else { Err(HmbError::PermissionDenied) }
    }
    fn required_for(domain: &str, op: u32) -> Option<&'static str> {
        match (domain, op) {
            (d, _) if d == domain::CORE => Some(capability::CORE_READ),
            (d, _) if d == domain::SERVICES_CLIENT => Some(capability::SERVICES_CLIENT_READ),
            (d, o) if d == domain::SERVICES_SERVER && o == op::services_server::LIST_LEVELS => {
                Some(capability::SERVICES_SERVER_READ)
            }
            (d, o) if d == domain::SERVICES_SERVER
                && matches!(o, op::services_server::RUN_COMMAND | op::services_server::RUN_COMMAND_WITH_OUTPUT) => {
                Some(capability::COMMANDS_RUN)
            }
            (d, o) if d == domain::SERVICES_SERVER && o == op::services_server::RUNTIME_LEVEL_DELETE => {
                Some(capability::RUNTIME_LEVEL_DELETE)
            }
            (d, _) if d == domain::AUDIO_MIC => Some(capability::AUDIO_MIC),
            (d, _) if d == domain::NET_UDP => Some(capability::NET_UDP),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HmbNative {
    pub permissions: PermissionPolicy,
    pub session_epoch: SessionEpoch,
    /// Caller identity for the permission gate; `""` = untrusted/anonymous.
    pub mod_id: String,
}

impl Default for HmbNative {
    fn default() -> Self {
        Self { permissions: PermissionPolicy::default(), session_epoch: SessionEpoch::new(1), mod_id: String::new() }
    }
}

/// TODO(engine-wiring): mount the `"hmb"` host module on the Wasmtime
/// `Linker` via `horizon-mixins` hooks into `horizon_mod_wasm` (SPEC §3.2
/// Option B). `mod_points` (Option A) is dead upstream on `11cd4438`.
/// Until the instantiation seam is marked `#[replaceable]` upstream, every
/// engine-backed op returns `BackendUnavailable` rather than faking success.
pub struct EngineBackend;
impl EngineBackend {
    pub fn new() -> Self { Self }
    pub fn call(&self, _domain: &str, _op: u32, _payload: &[u8]) -> Result<Vec<u8>> {
        Err(HmbError::BackendUnavailable)
    }
}
impl Default for EngineBackend {
    fn default() -> Self { Self::new() }
}

impl HmbNative {
    pub fn new() -> Self { Self::default() }
    pub fn with_permissions(permissions: PermissionPolicy) -> Self {
        Self { permissions, ..Self::default() }
    }
    pub fn advance_session(&mut self) { self.session_epoch.advance(); }

    pub fn capabilities(&self) -> Vec<String> {
        domain::ALL.iter().map(|s| s.to_string()).collect()
    }

    /// Host dispatch. `domain`/`op`/`payload` mirror the guest `Transport::call`.
    pub fn dispatch(&self, dom: &str, op: u32, payload: &[u8]) -> Result<Vec<u8>> {
        if payload.len() > limits::MAX_WIRE_BYTES { return Err(HmbError::BudgetExceeded); }
        if !domain::ALL.contains(&dom) { return Err(HmbError::UnsupportedDomain); }
        if let Some(cap) = PermissionPolicy::required_for(dom, op) {
            self.permissions.require(&self.mod_id, cap)?;
        }
        match dom {
            d if d == domain::CORE => self.dispatch_core(op, payload),
            d if d == domain::SERVICES_SERVER && op == op::services_server::LIST_LEVELS => {
                // TODO(engine-wiring): count real levels via ServicesServerHost::levels()
                Err(HmbError::BackendUnavailable)
            }
            _ => Err(HmbError::UnsupportedOp),
        }
    }

    fn dispatch_core(&self, op: u32, payload: &[u8]) -> Result<Vec<u8>> {
        match op {
            o if o == op::core::PROTOCOL_VERSION => crate::protocol::PROTOCOL_VERSION.encode(),
            o if o == op::core::HAS_CAPABILITY => {
                let want = String::decode(payload)?;
                self.capabilities().contains(&want).encode()
            }
            // Guest `capabilities()` expects bare Vec<String> on the wire.
            o if o == op::core::CAPABILITIES => self.capabilities().encode(),
            _ => Err(HmbError::UnsupportedOp),
        }
    }
}

impl crate::sdk::Transport for HmbNative {
    fn call(&self, dom: &str, op: u32, payload: &[u8]) -> Result<Vec<u8>> {
        self.dispatch(dom, op, payload)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_deny_privileged() {
        let p = PermissionPolicy::default();
        assert!(p.check("any", capability::CORE_READ));
        assert!(!p.check("any", capability::COMMANDS_RUN));
        assert!(!p.check("any", capability::AUDIO_MIC));
        assert!(!p.check("any", capability::NET_UDP));
        assert_eq!(p.require("any", capability::COMMANDS_RUN), Err(HmbError::PermissionDenied));
        let n = HmbNative::default();
        assert_eq!(n.dispatch(domain::AUDIO_MIC, op::audio::STREAM_OPEN, &[]), Err(HmbError::PermissionDenied));
        assert_eq!(n.dispatch(domain::NET_UDP, op::net_udp::SEND, &[]), Err(HmbError::PermissionDenied));
    }
    #[test]
    fn grant_allows_privileged() {
        let mut p = PermissionPolicy::default();
        p.grant("voicechat", capability::AUDIO_MIC);
        assert!(p.check("voicechat", capability::AUDIO_MIC));
        assert!(!p.check("other", capability::AUDIO_MIC));
        let mut n = HmbNative::with_permissions(p);
        n.mod_id = "voicechat".into();
        // Granted: passes gate, then hits UnsupportedOp (no audio backend yet).
        assert_eq!(n.dispatch(domain::AUDIO_MIC, op::audio::STREAM_OPEN, &[]), Err(HmbError::UnsupportedOp));
    }
    #[test]
    fn sdk_has_capability_roundtrip() {
        let n = HmbNative::default();
        assert!(crate::sdk::has_capability(&n, domain::CORE));
        assert!(!crate::sdk::has_capability(&n, "hmb:nope/v1"));
        assert_eq!(crate::sdk::protocol_version(&n).unwrap(), crate::protocol::PROTOCOL_VERSION);
        assert_eq!(crate::sdk::capabilities(&n).unwrap(), n.capabilities());
        assert!(crate::sdk::is_available(&n));
    }
    #[test]
    fn unknown_domain_and_op() {
        let n = HmbNative::default();
        assert_eq!(n.dispatch("hmb:nope/v1", 1, &[]), Err(HmbError::UnsupportedDomain));
        assert_eq!(n.dispatch(domain::CORE, 999, &[]), Err(HmbError::UnsupportedOp));
        assert_eq!(EngineBackend::new().call(domain::CORE, 1, &[]), Err(HmbError::BackendUnavailable));
    }
}

use mod_api::Hooks;

/// Hooks methods take `&self`; the epoch lives behind a Mutex.
/// ponytail: global singleton, one bridge per process is the design.
static SESSION: std::sync::LazyLock<std::sync::Mutex<HmbNative>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(HmbNative::new()));

#[derive(Default)]
pub struct HmbHooks;

/// Real native-mod Hooks (SPEC section 4.7), signatures per pinned SDK
/// 11cd4438 (surface.json): advance `session_epoch` on login; teardown
/// hooks are no-ops until the wasm transport lands. Unconditional: the
/// launcher prebuilt route refuses mods with a nonempty [features]
/// table and always passes `mod_api` as an extern, so a feature gate
/// would be dead code in both builds.
#[mod_api::horizon_mod]
impl Hooks for HmbHooks {
    fn client_player_logging_in(
        &self,
        _host: &mut dyn mod_api::ClientHost,
        _event: &mut mod_api::ClientPlayerLoggingInEvent,
    ) {
        if let Ok(mut s) = SESSION.lock() {
            s.advance_session();
        }
    }

    fn client_player_logging_out(
        &self,
        _host: &mut dyn mod_api::ClientHost,
        _event: &mut mod_api::ClientPlayerLoggingOutEvent,
    ) {
        // Teardown point (SPEC section 4.7): streams/sockets drop here;
        // the epoch advance on next login invalidates stale handles.
    }

    fn client_level_unload(
        &self,
        _host: &mut dyn mod_api::ClientHost,
        _event: &mut mod_api::ClientLevelUnloadEvent,
    ) {
        // World-scoped caches clear here once they exist; the network
        // session (and epoch) survives dimension changes (SPEC 4.7).
    }
}

/// Native harness entry point (no WASM transport needed).
/// Accepts `domain|op|payload_hex` (payload_hex optional) and returns lowercase hex.
pub fn dispatch_line(input: &str) -> Result<String> {
    let mut parts = input.trim().split('|');
    let dom = parts.next().filter(|v| !v.is_empty()).ok_or(HmbError::WireDecode)?;
    let op_s = parts.next().ok_or(HmbError::WireDecode)?;
    let op: u32 = op_s.trim().parse().map_err(|_| HmbError::WireDecode)?;
    let hexs = parts.next().unwrap_or("");
    let payload = unhex(hexs)?;
    let out = SESSION.lock().map_err(|_| HmbError::EngineError("session lock poisoned".into()))?.dispatch(dom, op, &payload)?;
    Ok(hex(&out))
}
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(s: &str) -> Result<Vec<u8>> {
    let s = s.trim();
    if s.len() % 2 != 0 { return Err(HmbError::WireDecode); }
    let mut out = Vec::with_capacity(s.len()/2);
    let bs = s.as_bytes();
    for i in (0..bs.len()).step_by(2) {
        let hi = (bs[i] as char).to_digit(16).ok_or(HmbError::WireDecode)?;
        let lo = (bs[i+1] as char).to_digit(16).ok_or(HmbError::WireDecode)?;
        out.push(((hi << 4) | lo) as u8);
    }
    Ok(out)
}
#[cfg(test)]
mod harness_tests {
    use super::*;
    #[test]
    fn harness_dispatch_line_core() {
        assert_eq!(dispatch_line("hmb:core/v1|1|").unwrap(), "01000000");
    }
    #[test]
    fn harness_denies_by_default() {
        assert_eq!(dispatch_line("hmb:services.server/v1|2|"), Err(HmbError::PermissionDenied));
    }
}
