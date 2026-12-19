//! Stable ids for IR entities.

/// Identity of an entity from its kind, name, and source position.
///
/// The same inputs always produce the same hex BLAKE3. The preimage has no random seed.
pub fn stable_id(kind: &str, name: &str, file: &str, line: u32, column: u32) -> String {
    let preimage = format!("{kind}\n{name}\n{file}\n{line}\n{column}");
    blake3::hash(preimage.as_bytes()).to_hex().to_string()
}
