//! Compilable consumer sketch (SPEC section 5.1).
//!
//! This file is checked by CI (`cargo check` on the standalone
//! `hmb-sdk`/`hmb-protocol` crates). It demonstrates the
//! capability-first, degrade-gracefully pattern without depending on
//! the still-blocked WASM transport (`mod_api` host types arrive once
//! the SDK is fully wired; see SPEC section 3.2).

use hmb_protocol::{domain, HmbError, Result};
use hmb_sdk::{capabilities, has_capability, is_available, protocol_version, Transport};

struct NoBridge;

impl Transport for NoBridge {
    fn call(&self, _domain: &str, _op: u32, _payload: &[u8]) -> Result<Vec<u8>> {
        Err(HmbError::BridgeUnavailable)
    }
}

fn main() {
    let t = NoBridge;
    // Capability-first pattern: absence of hmb-native is a normal path.
    let _ = is_available(&t);
    let _ = has_capability(&t, domain::SERVICES_SERVER);
    let _ = protocol_version(&t);
    let _ = capabilities(&t);
}
