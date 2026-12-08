//! Horizon Mixin Bridge (HMB) v0.1 wire protocol.
//!
//! Vendored into the standalone `mod-hmb` crate (launcher mods cannot
//! take workspace path deps). Little-endian, self-delimiting placeholder
//! codec mirroring `mod_api::Wire` for pinned SDK
//! `11cd4438f756aa5ed1fb90802dfde0cf7a9e38be`. No external crates.

use std::fmt;

pub const PROTOCOL_VERSION: u32 = 1;

pub mod domain {
    pub const CORE: &str = "hmb:core/v1";
    pub const SERVICES_SERVER: &str = "hmb:services.server/v1";
    pub const SERVICES_CLIENT: &str = "hmb:services.client/v1";
    pub const ENTITY_PART: &str = "hmb:entity_part/v1";
    pub const AUDIO_MIC: &str = "hmb:audio.mic/v1";
    pub const AUDIO_PLAYBACK: &str = "hmb:audio.playback/v1";
    pub const AUDIO_OPUS: &str = "hmb:audio.opus/v1";
    pub const NET_UDP: &str = "hmb:net.udp/v1";
    pub const ALL: [&str; 8] = [
        CORE, SERVICES_SERVER, SERVICES_CLIENT, ENTITY_PART,
        AUDIO_MIC, AUDIO_PLAYBACK, AUDIO_OPUS, NET_UDP,
    ];
}

pub mod op {
    pub mod core {
        pub const PROTOCOL_VERSION: u32 = 1;
        pub const HAS_CAPABILITY: u32 = 2;
        pub const CAPABILITIES: u32 = 3;
    }
    pub mod services_server {
        pub const LIST_LEVELS: u32 = 1;
        pub const RUN_COMMAND: u32 = 2;
        pub const RUN_COMMAND_WITH_OUTPUT: u32 = 3;
        pub const PROFILES_RESOLVE: u32 = 4;
        pub const RUNTIME_LEVEL_OPEN: u32 = 5;
        pub const RUNTIME_LEVEL_UNLOAD: u32 = 6;
        pub const RUNTIME_LEVEL_DELETE: u32 = 7;
    }
    pub mod services_client {
        pub const INSTANCE_GROUPS: u32 = 1;
        pub const CLIENT_SESSION: u32 = 2;
    }
    pub mod audio {
        pub const STREAM_OPEN: u32 = 1;
        pub const STREAM_FRAME: u32 = 2;
        pub const STREAM_CLOSE: u32 = 3;
    }
    pub mod net_udp {
        pub const SEND: u32 = 1;
        pub const RECV: u32 = 2;
    }
}

pub mod limits {
    pub const MAX_WIRE_BYTES: usize = 1024 * 1024;
    pub const MAX_DEPTH: usize = 32;
    pub const AUDIO_FRAME_SAMPLES: usize = 960;
    pub const AUDIO_RING_FRAMES: usize = 12;
    pub const UDP_MAX_PAYLOAD: usize = 1400;
}

#[derive(Debug, Clone, PartialEq, Eq)]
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

impl fmt::Display for HmbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BridgeUnavailable => write!(f, "bridge unavailable"),
            Self::UnsupportedDomain => write!(f, "unsupported domain"),
            Self::UnsupportedOp => write!(f, "unsupported op"),
            Self::PermissionDenied => write!(f, "permission denied"),
            Self::WrongPhase => write!(f, "wrong phase"),
            Self::WrongSide => write!(f, "wrong side"),
            Self::BudgetExceeded => write!(f, "budget exceeded"),
            Self::WireDecode => write!(f, "wire decode error"),
            Self::ReentrancyBlocked => write!(f, "reentrancy blocked"),
            Self::BackendUnavailable => write!(f, "backend unavailable"),
            Self::EngineError(m) => write!(f, "engine error: {m}"),
        }
    }
}
impl std::error::Error for HmbError {}

pub type Result<T> = std::result::Result<T, HmbError>;

fn check_size(n: usize) -> Result<()> {
    if n > limits::MAX_WIRE_BYTES { Err(HmbError::BudgetExceeded) } else { Ok(()) }
}
fn check_depth(d: usize) -> Result<()> {
    if d > limits::MAX_DEPTH { Err(HmbError::BudgetExceeded) } else { Ok(()) }
}

/// Encode `self` at structural `depth` (root = 0). Must stay within limits.
pub trait WireEncode {
    fn encode_with_depth(&self, out: &mut Vec<u8>, depth: usize) -> Result<()>;
    fn encode(&self) -> Result<Vec<u8>> {
        let mut v = Vec::new();
        self.encode_with_depth(&mut v, 0)?;
        check_size(v.len())?;
        Ok(v)
    }
}

/// Decode from `buf` at `pos`, advancing it. Trailing bytes are the caller's problem to reject.
pub trait WireDecode: Sized {
    fn decode_with_depth(buf: &[u8], pos: &mut usize, depth: usize) -> Result<Self>;
    fn decode(buf: &[u8]) -> Result<Self> {
        check_size(buf.len())?;
        let mut p = 0;
        let v = Self::decode_with_depth(buf, &mut p, 0)?;
        if p != buf.len() { return Err(HmbError::WireDecode); }
        Ok(v)
    }
}

fn need(buf: &[u8], pos: usize, n: usize) -> Result<()> {
    if pos.saturating_add(n) > buf.len() { Err(HmbError::WireDecode) } else { Ok(()) }
}

impl WireEncode for u32 {
    fn encode_with_depth(&self, out: &mut Vec<u8>, _d: usize) -> Result<()> {
        out.extend_from_slice(&self.to_le_bytes()); Ok(())
    }
}
impl WireDecode for u32 {
    fn decode_with_depth(buf: &[u8], pos: &mut usize, _d: usize) -> Result<Self> {
        need(buf, *pos, 4)?;
        let v = u32::from_le_bytes(buf[*pos..*pos + 4].try_into().map_err(|_| HmbError::WireDecode)?);
        *pos += 4; Ok(v)
    }
}
impl WireEncode for u64 {
    fn encode_with_depth(&self, out: &mut Vec<u8>, _d: usize) -> Result<()> {
        out.extend_from_slice(&self.to_le_bytes()); Ok(())
    }
}
impl WireDecode for u64 {
    fn decode_with_depth(buf: &[u8], pos: &mut usize, _d: usize) -> Result<Self> {
        need(buf, *pos, 8)?;
        let v = u64::from_le_bytes(buf[*pos..*pos + 8].try_into().map_err(|_| HmbError::WireDecode)?);
        *pos += 8; Ok(v)
    }
}
impl WireEncode for bool {
    fn encode_with_depth(&self, out: &mut Vec<u8>, _d: usize) -> Result<()> {
        out.push(u8::from(*self)); Ok(())
    }
}
impl WireDecode for bool {
    fn decode_with_depth(buf: &[u8], pos: &mut usize, _d: usize) -> Result<Self> {
        need(buf, *pos, 1)?;
        let v = match buf[*pos] { 0 => false, 1 => true, _ => return Err(HmbError::WireDecode) };
        *pos += 1; Ok(v)
    }
}
impl WireEncode for String {
    fn encode_with_depth(&self, out: &mut Vec<u8>, d: usize) -> Result<()> {
        check_depth(d)?; check_size(self.len())?;
        (self.len() as u32).encode_with_depth(out, d + 1)?;
        out.extend_from_slice(self.as_bytes()); Ok(())
    }
}
impl WireDecode for String {
    fn decode_with_depth(buf: &[u8], pos: &mut usize, d: usize) -> Result<Self> {
        check_depth(d)?;
        let n = u32::decode_with_depth(buf, pos, d + 1)? as usize;
        check_size(n)?; need(buf, *pos, n)?;
        let s = std::str::from_utf8(&buf[*pos..*pos + n]).map_err(|_| HmbError::WireDecode)?;
        *pos += n; Ok(s.to_owned())
    }
}
impl WireEncode for Vec<String> {
    fn encode_with_depth(&self, out: &mut Vec<u8>, d: usize) -> Result<()> {
        check_depth(d)?;
        (self.len() as u32).encode_with_depth(out, d + 1)?;
        for s in self { s.encode_with_depth(out, d + 1)?; }
        Ok(())
    }
}
impl WireDecode for Vec<String> {
    fn decode_with_depth(buf: &[u8], pos: &mut usize, d: usize) -> Result<Self> {
        check_depth(d)?;
        let n = u32::decode_with_depth(buf, pos, d + 1)? as usize;
        let mut v = Vec::with_capacity(n.min(1024));
        for _ in 0..n { v.push(String::decode_with_depth(buf, pos, d + 1)?); }
        Ok(v)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityInfo {
    pub protocol_version: u32,
    pub domains: Vec<String>,
    pub session_epoch: u64,
}
impl WireEncode for CapabilityInfo {
    fn encode_with_depth(&self, out: &mut Vec<u8>, d: usize) -> Result<()> {
        self.protocol_version.encode_with_depth(out, d)?;
        self.domains.encode_with_depth(out, d)?;
        self.session_epoch.encode_with_depth(out, d)?;
        Ok(())
    }
}
impl WireDecode for CapabilityInfo {
    fn decode_with_depth(buf: &[u8], pos: &mut usize, d: usize) -> Result<Self> {
        Ok(Self {
            protocol_version: u32::decode_with_depth(buf, pos, d)?,
            domains: Vec::<String>::decode_with_depth(buf, pos, d)?,
            session_epoch: u64::decode_with_depth(buf, pos, d)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handshake {
    pub protocol_version: u32,
    pub session_epoch: u64,
}
impl WireEncode for Handshake {
    fn encode_with_depth(&self, out: &mut Vec<u8>, d: usize) -> Result<()> {
        self.protocol_version.encode_with_depth(out, d)?;
        self.session_epoch.encode_with_depth(out, d)?;
        Ok(())
    }
}
impl WireDecode for Handshake {
    fn decode_with_depth(buf: &[u8], pos: &mut usize, d: usize) -> Result<Self> {
        Ok(Self {
            protocol_version: u32::decode_with_depth(buf, pos, d)?,
            session_epoch: u64::decode_with_depth(buf, pos, d)?,
        })
    }
}

/// Monotonic per-connection-session epoch (SPEC §4.4 stale-handle fence).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct SessionEpoch(pub u64);
impl SessionEpoch {
    pub fn new(v: u64) -> Self { Self(v) }
    pub fn get(self) -> u64 { self.0 }
    pub fn advance(&mut self) { self.0 = self.0.wrapping_add(1); }
}
impl WireEncode for SessionEpoch {
    fn encode_with_depth(&self, out: &mut Vec<u8>, d: usize) -> Result<()> { self.0.encode_with_depth(out, d) }
}
impl WireDecode for SessionEpoch {
    fn decode_with_depth(buf: &[u8], pos: &mut usize, d: usize) -> Result<Self> {
        Ok(Self(u64::decode_with_depth(buf, pos, d)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_scalars_and_strings() {
        assert_eq!(u32::decode(&42u32.encode().unwrap()).unwrap(), 42);
        assert_eq!(u64::decode(&u64::MAX.encode().unwrap()).unwrap(), u64::MAX);
        assert_eq!(bool::decode(&true.encode().unwrap()).unwrap(), true);
        let s = "hmb:core/v1".to_string();
        assert_eq!(String::decode(&s.encode().unwrap()).unwrap(), s);
        let v = vec!["a".to_string(), "b".to_string()];
        assert_eq!(Vec::<String>::decode(&v.encode().unwrap()).unwrap(), v);
        let h = Handshake { protocol_version: PROTOCOL_VERSION, session_epoch: 7 };
        assert_eq!(Handshake::decode(&h.encode().unwrap()).unwrap(), h);
        let c = CapabilityInfo { protocol_version: 1, domains: domain::ALL.iter().map(|s| s.to_string()).collect(), session_epoch: 3 };
        assert_eq!(CapabilityInfo::decode(&c.encode().unwrap()).unwrap(), c);
    }
    #[test]
    fn size_and_depth_limits_error() {
        let big = vec![0u8; limits::MAX_WIRE_BYTES + 1];
        assert_eq!(String::decode(&big), Err(HmbError::BudgetExceeded));
        assert_eq!(String::decode_with_depth(b"x", &mut 0, limits::MAX_DEPTH + 1), Err(HmbError::BudgetExceeded));
        assert_eq!(u32::decode(&[1, 2]), Err(HmbError::WireDecode));
        assert_eq!(bool::decode(&[9]), Err(HmbError::WireDecode));
    }
    #[test]
    fn epoch_advances() {
        let mut e = SessionEpoch::new(41);
        e.advance();
        assert_eq!(e.get(), 42);
    }
}
