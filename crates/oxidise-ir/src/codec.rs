//! JSON and the length-prefixed encoding of an [`IrBundle`].

use super::{IrBundle, IrError, SCHEMA_VERSION};

/// Serialises a bundle as canonical JSON. Field order follows the struct definition.
pub fn to_json(bundle: &IrBundle) -> Result<Vec<u8>, IrError> {
    bundle.check_version()?;
    serde_json::to_vec(bundle).map_err(|err| IrError::Codec {
        detail: err.to_string(),
    })
}

/// Reads JSON produced by [`to_json`] and rejects the wrong schema version.
pub fn from_json(bytes: &[u8]) -> Result<IrBundle, IrError> {
    let bundle: IrBundle = serde_json::from_slice(bytes).map_err(|err| IrError::Codec {
        detail: err.to_string(),
    })?;
    bundle.check_version()?;
    Ok(bundle)
}

const MAGIC: &[u8; 4] = b"OXIR";
const FORMAT_VERSION: u16 = 1;

/// Length-prefixed encoding of the canonical JSON.
///
/// The layout is `OXIR`, a little-endian format version of 1, a little-endian `u64` byte length,
/// then the JSON bytes. This is the SP-05 fallback named in ADR-014. It is not smaller than JSON.
pub fn to_binary(bundle: &IrBundle) -> Result<Vec<u8>, IrError> {
    let json = to_json(bundle)?;
    let mut out = Vec::with_capacity(4 + 2 + 8 + json.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    let len = u64::try_from(json.len()).map_err(|err| IrError::Codec {
        detail: err.to_string(),
    })?;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&json);
    Ok(out)
}

/// Inverse of [`to_binary`].
pub fn from_binary(bytes: &[u8]) -> Result<IrBundle, IrError> {
    if bytes.len() < 14 || &bytes[..4] != MAGIC {
        return Err(IrError::Codec {
            detail: format!("length-prefixed header is not OXIR schema {SCHEMA_VERSION}"),
        });
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != FORMAT_VERSION {
        return Err(IrError::Codec {
            detail: format!("length-prefixed format version {version} is not {FORMAT_VERSION}"),
        });
    }
    let len = u64::from_le_bytes(bytes[6..14].try_into().map_err(
        |err: std::array::TryFromSliceError| IrError::Codec {
            detail: err.to_string(),
        },
    )?);
    let len = usize::try_from(len).map_err(|err| IrError::Codec {
        detail: err.to_string(),
    })?;
    let rest = &bytes[14..];
    if rest.len() != len {
        return Err(IrError::Codec {
            detail: format!(
                "length-prefixed payload is {} bytes, header says {len}",
                rest.len()
            ),
        });
    }
    from_json(rest)
}
