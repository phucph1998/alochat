//! Native port of Zalo sync-v2 metadata and message decryption.
//! Oracle provenance and synthetic fixtures: `rust/research/sync-crypto.md`.
use crate::error::{Result, ZaloError};
use chacha20poly1305::{
    ChaCha20Poly1305, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use hmac::{Hmac, Mac};
use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha20Rng;
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

pub struct KeyPair {
    pub public_key: [u8; 33],
    private_key: [u8; 32],
}

impl Drop for KeyPair {
    fn drop(&mut self) {
        self.private_key.zeroize();
    }
}

impl KeyPair {
    pub fn generate() -> Self {
        let mut private = Zeroizing::new([0; 32]);
        rand::thread_rng().fill_bytes(private.as_mut());
        private[0] &= 248;
        private[31] &= 127;
        private[31] |= 64;
        Self {
            public_key: crate::signal::public_key_from_private(&private),
            private_key: *private,
        }
    }
}

pub struct Metadata {
    pub plaintext: Vec<u8>,
    pub session_record: Vec<u8>,
}

fn invalid(message: &str) -> ZaloError {
    ZaloError::Crypto(format!("Sync-v2: {message}"))
}

fn varint(data: &[u8], cursor: &mut usize) -> Result<u64> {
    let mut out = 0;
    for shift in (0..70).step_by(7) {
        let b = *data
            .get(*cursor)
            .ok_or_else(|| invalid("truncated protobuf"))?;
        *cursor += 1;
        if shift == 63 && b > 1 {
            return Err(invalid("protobuf varint overflow"));
        }
        out |= u64::from(b & 127) << shift;
        if b < 128 {
            return Ok(out);
        }
    }
    Err(invalid("invalid protobuf varint"))
}

type Fields<'a> = ([Option<&'a [u8]>; 8], [u64; 8]);
fn fields(data: &[u8]) -> Result<Fields<'_>> {
    if data.len() > 64 * 1024 * 1024 {
        return Err(invalid("input exceeds 64 MiB"));
    }
    let mut bytes = [None; 8];
    let mut numbers = [0; 8];
    let mut cursor = 0;
    while cursor < data.len() {
        let tag = varint(data, &mut cursor)?;
        let field = (tag >> 3) as usize;
        let wire = tag & 7;
        if field == 0 {
            return Err(invalid("protobuf field zero"));
        }
        if wire == 0 {
            let number = varint(data, &mut cursor)?;
            if field < 8 {
                numbers[field] = number;
            }
            continue;
        }
        let count = match wire {
            1 => 8,
            2 => usize::try_from(varint(data, &mut cursor)?)
                .map_err(|_| invalid("protobuf length overflow"))?,
            5 => 4,
            _ => return Err(invalid("unsupported protobuf wire type")),
        };
        let end = cursor
            .checked_add(count)
            .filter(|&end| end <= data.len())
            .ok_or_else(|| invalid("truncated protobuf field"))?;
        if field < 8 && wire == 2 {
            bytes[field] = Some(&data[cursor..end]);
        }
        cursor = end;
    }
    Ok((bytes, numbers))
}

fn required<'a>(
    values: &[Option<&'a [u8]>; 8],
    field: usize,
    size: Option<usize>,
) -> Result<&'a [u8]> {
    let v = values[field].ok_or_else(|| invalid("missing protobuf field"))?;
    if size.is_some_and(|s| s != v.len()) {
        return Err(invalid("invalid protobuf field length"));
    }
    Ok(v)
}

fn hkdf(salt: &[u8], ikm: &[u8], info: &[u8]) -> Result<Zeroizing<[u8; 32]>> {
    let mut mac =
        <Hmac<Sha256> as Mac>::new_from_slice(salt).map_err(|_| invalid("invalid HKDF salt"))?;
    mac.update(ikm);
    let mut prk = mac.finalize().into_bytes();
    let mut mac =
        <Hmac<Sha256> as Mac>::new_from_slice(&prk).map_err(|_| invalid("invalid HKDF key"))?;
    prk.zeroize();
    mac.update(info);
    mac.update(&[1]);
    let mut expanded = mac.finalize().into_bytes();
    let mut out = Zeroizing::new([0; 32]);
    out.copy_from_slice(&expanded);
    expanded.zeroize();
    Ok(out)
}

fn aead(key: &[u8], blob: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
    if blob.len() < 28 {
        return Err(invalid("truncated authenticated ciphertext"));
    }
    let cipher = ChaCha20Poly1305::new_from_slice(key).map_err(|_| invalid("invalid AEAD key"))?;
    cipher
        .decrypt(
            Nonce::from_slice(&blob[..12]),
            Payload {
                msg: &blob[12..],
                aad,
            },
        )
        .map_err(|_| invalid("authentication failed"))
}

fn valid_pair(pair: &KeyPair) -> Result<()> {
    if crate::signal::public_key_from_private(&pair.private_key) != pair.public_key {
        return Err(invalid("key pair does not match"));
    }
    Ok(())
}

fn agreement(private: &[u8; 32], public: &[u8]) -> Result<Zeroizing<[u8; 32]>> {
    let key = Zeroizing::new(crate::signal::x25519_dh(private, public)?);
    if key.iter().all(|&x| x == 0) {
        return Err(invalid("non-contributory Curve25519 key"));
    }
    Ok(key)
}

fn put_varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 128 {
        out.push((value as u8 & 127) | 128);
        value >>= 7;
    }
    out.push(value as u8);
}

fn record(id: &[u8], key: &[u8], aad: u64) -> Vec<u8> {
    let mut out = vec![10, 32];
    out.extend_from_slice(id);
    out.extend_from_slice(&[18, 32]);
    out.extend_from_slice(key);
    if aad != 0 {
        out.push(24);
        put_varint(&mut out, aad);
    }
    out
}

/// Authenticates sender metadata, unwraps the session seed, and decrypts its payload.
pub fn decrypt_metadata(data: &[u8], identity: &KeyPair, ephemeral: &KeyPair) -> Result<Metadata> {
    valid_pair(identity)?;
    valid_pair(ephemeral)?;
    let (bytes, numbers) = fields(data)?;
    let id = required(&bytes, 1, Some(32))?;
    let ssk = required(&bytes, 2, Some(125))?;
    let signature: &[u8; 64] = required(&bytes, 3, Some(64))?
        .try_into()
        .map_err(|_| invalid("signature length"))?;
    let sender = required(&bytes, 4, Some(33))?;
    if numbers[6] != 1 || sender[0] != 5 || ssk[32] != 1 {
        return Err(invalid("unsupported version or key type"));
    }
    let encrypted = required(&bytes, 5, None)?;
    let aad = numbers[7];
    let mut signed = vec![6, 3];
    signed.extend_from_slice(&aad.to_le_bytes());
    signed.extend_from_slice(ssk);
    if !crate::signal::xeddsa_verify(sender, &signed, signature) {
        return Err(invalid("invalid metadata signature"));
    }
    let sender_ephemeral = &ssk[33..65];
    let mut hash = Sha256::new();
    for shared in [
        agreement(&ephemeral.private_key, sender)?,
        agreement(&identity.private_key, sender)?,
        agreement(&ephemeral.private_key, sender_ephemeral)?,
    ] {
        hash.update(shared.as_slice());
    }
    let mut ikm = hash.finalize();
    let mut rng = ChaCha20Rng::seed_from_u64(aad);
    let mut info = vec![1];
    info.extend_from_slice(&sender[1..]);
    info.extend_from_slice(&identity.public_key[1..]);
    info.extend_from_slice(&ephemeral.public_key[1..]);
    info.extend_from_slice(sender_ephemeral);
    info.extend_from_slice(&rng.next_u64().to_le_bytes());
    let wrap_key = hkdf(&[0; 32], &ikm, &info)?;
    ikm.zeroize();
    let seed = Zeroizing::new(aead(
        wrap_key.as_slice(),
        &ssk[65..],
        b"\x01ZaloTrustedSync",
    )?);
    if seed.len() != 32 {
        return Err(invalid("invalid unwrapped seed length"));
    }
    let key = hkdf(&ssk[..32], &seed, b"ZaloSyncKey")?;
    let mut meta_aad = id.to_vec();
    meta_aad.extend_from_slice(&rng.next_u64().to_le_bytes());
    meta_aad.push(1);
    let plaintext = aead(key.as_slice(), encrypted, &meta_aad)?;
    Ok(Metadata {
        plaintext,
        session_record: record(id, key.as_slice(), aad),
    })
}

/// Decrypts one message chunk using the authenticated metadata's session record.
pub fn decrypt_message(data: &[u8], session_record: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 60 || data.len() > 64 * 1024 * 1024 {
        return Err(invalid("invalid message ciphertext length"));
    }
    let (bytes, numbers) = fields(session_record)?;
    let id = required(&bytes, 1, Some(32))?;
    let secret = required(&bytes, 2, Some(32))?;
    let key = hkdf(&data[..32], secret, b"ZaloSyncMsgSecure")?;
    let mut aad = id.to_vec();
    aad.extend_from_slice(&numbers[3].to_le_bytes());
    aad.push(1);
    aad.extend_from_slice(&data[..32]);
    aead(key.as_slice(), &data[32..], &aad)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Option<serde_json::Value> {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../analysis/sync-crypto-fixture.json"
        );
        let raw = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&raw).ok()
    }
    fn bytes(v: &serde_json::Value) -> Vec<u8> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_u64().unwrap() as u8)
            .collect()
    }
    fn pair(v: &serde_json::Value) -> KeyPair {
        KeyPair {
            public_key: bytes(&v["publicKey"]).try_into().unwrap(),
            private_key: bytes(&v["privateKey"]).try_into().unwrap(),
        }
    }
    #[test]
    fn original_wasm_metadata_and_message_decrypt_exactly() {
        let Some(f) = fixture() else {
            return;
        };
        let m = decrypt_metadata(
            &bytes(&f["metadata_encrypted"]["ciphertext"]),
            &pair(&f["bob"]),
            &pair(&f["ephemeral"]),
        )
        .unwrap();
        assert_eq!(m.plaintext, bytes(&f["plaintext"]));
        assert_eq!(
            m.session_record,
            bytes(&f["metadata_decrypted"]["sessionRecord"])
        );
        assert_eq!(
            decrypt_message(&bytes(&f["message"]["ciphertext"]), &m.session_record).unwrap(),
            bytes(&f["plaintext"])
        );
    }
    #[test]
    fn original_wasm_signature_domain_is_verified() {
        let Some(f) = fixture() else {
            return;
        };
        let data = bytes(&f["metadata_encrypted"]["ciphertext"]);
        let record = bytes(&f["metadata_decrypted"]["sessionRecord"]);
        // Synthetic fixture layout known from decoded original protobuf.
        let mut aad = 0u64;
        let mut shift = 0;
        for &b in &record[69..] {
            aad |= u64::from(b & 127) << shift;
            shift += 7;
        }
        let mut signed = vec![6, 3];
        signed.extend_from_slice(&aad.to_le_bytes());
        signed.extend_from_slice(&data[36..161]);
        let sig: [u8; 64] = data[163..227].try_into().unwrap();
        assert!(crate::signal::xeddsa_verify(
            &bytes(&f["alice"]["publicKey"]),
            &signed,
            &sig
        ));
    }
    #[test]
    fn original_wasm_boundary_corpus_and_tampering_match() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../analysis/sync-crypto-cases.json"
        );
        let Ok(raw) = std::fs::read_to_string(path) else {
            return;
        };
        let corpus: serde_json::Value = serde_json::from_str(&raw).unwrap();
        for f in corpus["cases"].as_array().unwrap() {
            let identity = pair(&f["bob"]);
            let ephemeral = pair(&f["ephemeral"]);
            let m = decrypt_metadata(&bytes(&f["metadata"]), &identity, &ephemeral).unwrap();
            assert_eq!(m.plaintext, bytes(&f["plaintext"]));
            assert_eq!(m.session_record, bytes(&f["session_record"]));
            assert_eq!(
                decrypt_message(&bytes(&f["message"]), &m.session_record).unwrap(),
                bytes(&f["plaintext"])
            );
            for probe in f["rejected"].as_array().unwrap() {
                let metadata = probe["target"] == "metadata";
                let mut changed = bytes(&f[if metadata { "metadata" } else { "message" }]);
                changed[probe["offset"].as_u64().unwrap() as usize] ^= 1;
                let rejected = if metadata {
                    decrypt_metadata(&changed, &identity, &ephemeral).is_err()
                } else {
                    decrypt_message(&changed, &m.session_record).is_err()
                };
                assert_eq!(rejected, probe["rejected"].as_bool().unwrap());
            }
        }
    }
    #[test]
    fn rejects_truncation_wrong_keys_and_invalid_session_record() {
        let Some(f) = fixture() else {
            return;
        };
        let data = bytes(&f["metadata_encrypted"]["ciphertext"]);
        let identity = pair(&f["bob"]);
        let ephemeral = pair(&f["ephemeral"]);
        for n in 0..data.len() {
            assert!(decrypt_metadata(&data[..n], &identity, &ephemeral).is_err());
        }
        assert!(decrypt_metadata(&data, &KeyPair::generate(), &ephemeral).is_err());
        assert!(decrypt_metadata(&data, &identity, &KeyPair::generate()).is_err());
        let mut bad = pair(&f["bob"]);
        bad.public_key[5] ^= 1;
        assert!(decrypt_metadata(&data, &bad, &ephemeral).is_err());
        let msg = bytes(&f["message"]["ciphertext"]);
        let record = bytes(&f["metadata_decrypted"]["sessionRecord"]);
        for n in 0..msg.len() {
            assert!(decrypt_message(&msg[..n], &record).is_err());
        }
        for n in 0..record.len() {
            assert!(decrypt_message(&msg, &record[..n]).is_err());
        }
        assert!(agreement(&identity.private_key, &[0; 32]).is_err());
        assert!(fields(&[8, 255, 255, 255, 255, 255, 255, 255, 255, 255, 2]).is_err());
    }
}
