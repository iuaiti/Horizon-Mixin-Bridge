//! HMB v0.1 guest-side SDK, vendored as `crate::sdk` in the standalone
//! `mod-hmb` crate (the standalone `hmb-sdk` crate remains the reference
//! implementation for WASM authors). It depends only on `crate::protocol`.
//!
//! TODO(sdk-available): replace marker host traits with real `mod_api` host
//! types (`Host` / `ServerHost` / `ClientHost`) once the Horizon SDK is
//! vendored; keep the witness-bounded signatures so wrong-side calls stay
//! compile-time errors (SPEC §4.1).

use crate::protocol::{domain, op, Result, WireDecode, WireEncode};

/// Pluggable bridge transport. Production wires this to WASM `hmb_call`
/// (SPEC §3.2 Option B; `mod_points` is dead upstream). Tests use fakes.
/// Errors degrade per SPEC §3.2 `if_installed`.
pub trait Transport {
    fn call(&self, domain: &str, op: u32, payload: &[u8]) -> Result<Vec<u8>>;
}

/// Read-only / shared host witness. TODO: `&dyn mod_api::Host`.
pub trait ReadHost {}
/// Server host witness. TODO: `&mut dyn mod_api::ServerHost`.
pub trait ServerHostWitness {}
/// Client host witness. TODO: `&mut dyn mod_api::ClientHost`.
pub trait ClientHostWitness {}

pub fn protocol_version<T: Transport>(t: &T) -> Result<u32> {
    let r = t.call(domain::CORE, op::core::PROTOCOL_VERSION, &[])?;
    u32::decode(&r)
}

/// Protocol version with a read-host witness (SPEC section 4.1 shared queries).
/// Kept alongside the transport-only form, which is the `if_installed` probe.
pub fn protocol_version_with_host<T: Transport>(t: &T, _host: &dyn ReadHost) -> Result<u32> {
    protocol_version(t)
}

pub fn is_available<T: Transport>(t: &T) -> bool {
    protocol_version(t).is_ok()
}

pub fn has_capability<T: Transport>(t: &T, cap_domain: &str) -> bool {
    let Ok(payload) = cap_domain.to_owned().encode() else { return false };
    match t.call(domain::CORE, op::core::HAS_CAPABILITY, &payload) {
        Ok(r) => bool::decode(&r).unwrap_or(false),
        Err(_) => false,
    }
}

pub fn capabilities<T: Transport>(t: &T) -> Result<Vec<String>> {
    let r = t.call(domain::CORE, op::core::CAPABILITIES, &[])?;
    Vec::<String>::decode(&r)
}

pub mod services {
    pub mod server {
        use crate::protocol::{domain, op, Result, WireDecode, WireEncode};
        use crate::sdk::{Transport, ServerHostWitness};
        /// Count of loaded levels via `services.server/v1`. Server-side only.
        pub fn list_levels<T: Transport>(t: &T, _host: &dyn ServerHostWitness) -> Result<usize> {
            let r = t.call(domain::SERVICES_SERVER, op::services_server::LIST_LEVELS, &[])?;
            Ok(u32::decode(&r)? as usize)
        }
    }
    pub mod client {
        use crate::protocol::{domain, op, Result, WireDecode, WireEncode};
        use crate::sdk::{Transport, ClientHostWitness};
        /// Count of managed instance groups. Client-side only.
        pub fn instance_groups<T: Transport>(t: &T, _host: &dyn ClientHostWitness) -> Result<usize> {
            let r = t.call(domain::SERVICES_CLIENT, op::services_client::INSTANCE_GROUPS, &[])?;
            Ok(u32::decode(&r)? as usize)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{HmbError, WireEncode};
    struct FakeOk;
    struct FakeDown;
    impl Transport for FakeOk {
        fn call(&self, dom: &str, op: u32, _p: &[u8]) -> Result<Vec<u8>> {
            match (dom, op) {
                (d, o) if d == domain::CORE && o == op::core::PROTOCOL_VERSION => 1u32.encode(),
                (d, o) if d == domain::CORE && o == op::core::CAPABILITIES => {
                    vec![domain::CORE.to_string()].encode()
                }
                (d, o) if d == domain::CORE && o == op::core::HAS_CAPABILITY => {
                    // payload is encoded domain string; echo true for core
                    true.encode()
                }
                (d, o) if d == domain::SERVICES_SERVER && o == op::services_server::LIST_LEVELS => 3u32.encode(),
                _ => Err(HmbError::UnsupportedOp),
            }
        }
    }
    impl Transport for FakeDown {
        fn call(&self, _d: &str, _o: u32, _p: &[u8]) -> Result<Vec<u8>> {
            Err(HmbError::BridgeUnavailable)
        }
    }
    struct ServerHost;
    impl ServerHostWitness for ServerHost {}
    #[test]
    fn fake_roundtrip_and_degrade() {
        assert_eq!(protocol_version(&FakeOk).unwrap(), 1);
        assert!(is_available(&FakeOk));
        assert!(!is_available(&FakeDown));
        assert!(has_capability(&FakeOk, domain::CORE));
        assert!(!has_capability(&FakeDown, domain::CORE));
        assert_eq!(capabilities(&FakeOk).unwrap(), vec![domain::CORE.to_string()]);
        assert_eq!(services::server::list_levels(&FakeOk, &ServerHost).unwrap(), 3);
        assert_eq!(services::server::list_levels(&FakeDown, &ServerHost), Err(HmbError::BridgeUnavailable));
    }
}
