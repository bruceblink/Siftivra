use siftivra_core::reading::ReadingScope;

const LOCAL_NODE_SCOPE: &str = "desktop";
const REMOTE_NODE_SCOPE_PREFIX: &str = "desktop-endpoint-v1:";
const HEX: &[u8; 16] = b"0123456789abcdef";

pub(crate) fn local_reading_scope() -> ReadingScope {
    ReadingScope::new(LOCAL_NODE_SCOPE, "local", "default").expect("desktop reading scope is valid")
}

/// Gives a remote service a stable, bounded node scope without storing its URL.
pub(crate) fn endpoint_reading_scope(base_url: &str) -> ReadingScope {
    let endpoint_hash = ring::digest::digest(&ring::digest::SHA256, base_url.as_bytes());
    let mut node_scope = String::with_capacity(REMOTE_NODE_SCOPE_PREFIX.len() + 64);
    node_scope.push_str(REMOTE_NODE_SCOPE_PREFIX);
    for byte in endpoint_hash.as_ref() {
        node_scope.push(HEX[(byte >> 4) as usize] as char);
        node_scope.push(HEX[(byte & 0x0f) as usize] as char);
    }
    ReadingScope::new(node_scope, "local", "default")
        .expect("hashed desktop endpoint reading scope is valid")
}
