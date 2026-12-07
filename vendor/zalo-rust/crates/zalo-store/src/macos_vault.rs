//! Authenticated macOS vault envelope. Keychain access is separate from format tests.
//!
//! Format: ZLMACV1\0 | 96-bit nonce | AES-256-GCM ciphertext and 128-bit tag.
//! The version header and the caller's vault-type entropy are authenticated as AAD.
//! Source APIs: security-framework 3.7 `SecKeychain::{default,find_generic_password,
//! add_generic_password}` and aes-gcm 0.10 `Aead::{encrypt,decrypt}`.
//! https://docs.rs/security-framework/3.7.0/security_framework/os/macos/keychain/struct.SecKeychain.html
//! https://docs.rs/aes-gcm/0.10.3/aes_gcm/

use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use rand::RngCore;
use security_framework::os::macos::keychain::SecKeychain;
use zeroize::Zeroizing;

use crate::error::{Result, StoreError};

const MAGIC: &[u8; 8] = b"ZLMACV1\0";
const NONCE_LEN: usize = 12;
const TAG_LEN: usize = 16;
type EnvelopeResult<T> = std::result::Result<T, &'static str>;
const KEYCHAIN_SERVICE: &str = "com.zingalo.session-vault";
const KEYCHAIN_ACCOUNT: &str = "aes256-gcm-master-v1";
// Apple Security's errSecItemNotFound and errSecDuplicateItem OSStatus values.
const ITEM_NOT_FOUND: i32 = -25300;
const DUPLICATE_ITEM: i32 = -25299;

fn keychain_error(operation: &str, error: security_framework::base::Error) -> StoreError {
    StoreError::Crypto(format!(
        "macOS Keychain {operation} failed (status {})",
        error.code()
    ))
}

fn checked_key(bytes: &[u8]) -> Result<Zeroizing<[u8; 32]>> {
    if bytes.len() != 32 {
        return Err(StoreError::Crypto(
            "macOS vault key has an invalid length".into(),
        ));
    }
    let mut key = Zeroizing::new([0; 32]);
    key.copy_from_slice(bytes);
    Ok(key)
}

fn keychain_key(create: bool) -> Result<Zeroizing<[u8; 32]>> {
    let keychain = SecKeychain::default().map_err(|e| keychain_error("open", e))?;
    match keychain.find_generic_password(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT) {
        Ok((password, _)) => checked_key(password.as_ref()),
        Err(error) if create && error.code() == ITEM_NOT_FOUND => {
            let mut key = Zeroizing::new([0; 32]);
            rand::rngs::OsRng
                .try_fill_bytes(&mut *key)
                .map_err(|_| StoreError::Crypto("Could not generate macOS vault key".into()))?;
            // Add, never update: a competing first launch must not replace an existing key.
            match keychain.add_generic_password(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT, key.as_ref()) {
                Ok(()) => Ok(key),
                Err(error) if error.code() == DUPLICATE_ITEM => {
                    let (password, _) = keychain
                        .find_generic_password(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)
                        .map_err(|e| keychain_error("read", e))?;
                    checked_key(password.as_ref())
                }
                Err(error) => Err(keychain_error("create", error)),
            }
        }
        Err(error) => Err(keychain_error("read", error)),
    }
}

pub(super) fn protect_bytes(plaintext: &[u8], entropy: &[u8]) -> Result<Vec<u8>> {
    let key = keychain_key(true)?;
    let mut nonce = [0; NONCE_LEN];
    rand::rngs::OsRng
        .try_fill_bytes(&mut nonce)
        .map_err(|_| StoreError::Crypto("Could not generate macOS vault nonce".into()))?;
    encrypt_with_key(plaintext, entropy, &key, &nonce)
        .map_err(|message| StoreError::Crypto(message.into()))
}

pub(super) fn unprotect_bytes(ciphertext: &[u8], entropy: &[u8]) -> Result<Vec<u8>> {
    validate_envelope(ciphertext).map_err(|message| StoreError::Crypto(message.into()))?;
    // Reading a missing key must fail, not create a new key for existing ciphertext.
    let key = keychain_key(false)?;
    decrypt_with_key(ciphertext, entropy, &key)
        .map_err(|message| StoreError::Crypto(message.into()))
}

fn validate_envelope(ciphertext: &[u8]) -> EnvelopeResult<()> {
    if ciphertext.len() < MAGIC.len() + NONCE_LEN + TAG_LEN || !ciphertext.starts_with(MAGIC) {
        return Err("Invalid or unsupported macOS vault envelope");
    }
    Ok(())
}

fn encrypt_with_key(
    plaintext: &[u8],
    entropy: &[u8],
    key: &[u8; 32],
    nonce: &[u8; NONCE_LEN],
) -> EnvelopeResult<Vec<u8>> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| "Invalid macOS vault key")?;
    let aad = [MAGIC.as_slice(), entropy].concat();
    let encrypted = cipher
        .encrypt(
            &Nonce::from(*nonce),
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| "Could not encrypt macOS vault")?;
    let mut envelope = Vec::with_capacity(MAGIC.len() + NONCE_LEN + encrypted.len());
    envelope.extend_from_slice(MAGIC);
    envelope.extend_from_slice(nonce);
    envelope.extend_from_slice(&encrypted);
    Ok(envelope)
}

fn decrypt_with_key(ciphertext: &[u8], entropy: &[u8], key: &[u8; 32]) -> EnvelopeResult<Vec<u8>> {
    validate_envelope(ciphertext)?;
    let header_len = MAGIC.len() + NONCE_LEN;
    let nonce: [u8; NONCE_LEN] = ciphertext[MAGIC.len()..header_len]
        .try_into()
        .map_err(|_| "Invalid macOS vault nonce")?;
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| "Invalid macOS vault key")?;
    let aad = [MAGIC.as_slice(), entropy].concat();
    cipher
        .decrypt(
            &Nonce::from(nonce),
            Payload {
                msg: &ciphertext[header_len..],
                aad: &aad,
            },
        )
        .map_err(|_| "macOS vault authentication failed")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authenticated_roundtrip_hides_plaintext_and_binds_vault_type() {
        let key = [7; 32];
        let nonce = [3; NONCE_LEN];
        let plaintext = b"synthetic-cookie-never-a-real-session";
        let sealed = encrypt_with_key(plaintext, b"session", &key, &nonce).expect("encrypt");
        assert_eq!(
            sealed.len(),
            MAGIC.len() + NONCE_LEN + plaintext.len() + TAG_LEN
        );
        assert!(
            !sealed
                .windows(plaintext.len())
                .any(|part| part == plaintext)
        );
        assert_eq!(
            decrypt_with_key(&sealed, b"session", &key).expect("decrypt"),
            plaintext
        );
        assert!(decrypt_with_key(&sealed, b"account-index", &key).is_err());
        assert!(decrypt_with_key(&sealed, b"session", &[8; 32]).is_err());
    }

    #[test]
    fn envelope_rejects_every_tamper_and_truncation() {
        let sealed =
            encrypt_with_key(b"test", b"session", &[7; 32], &[3; NONCE_LEN]).expect("encrypt");
        for length in 0..sealed.len() {
            assert!(decrypt_with_key(&sealed[..length], b"session", &[7; 32]).is_err());
        }
        for position in 0..sealed.len() {
            let mut changed = sealed.clone();
            changed[position] ^= 1;
            assert!(decrypt_with_key(&changed, b"session", &[7; 32]).is_err());
        }
        let mut extended = sealed;
        extended.push(0);
        assert!(decrypt_with_key(&extended, b"session", &[7; 32]).is_err());
    }

    #[test]
    fn fresh_nonces_produce_distinct_envelopes_and_empty_payload_roundtrips() {
        let first = encrypt_with_key(b"", b"session", &[7; 32], &[3; NONCE_LEN]).expect("encrypt");
        let second = encrypt_with_key(b"", b"session", &[7; 32], &[4; NONCE_LEN]).expect("encrypt");
        assert_ne!(first, second);
        assert!(
            decrypt_with_key(&first, b"session", &[7; 32])
                .expect("decrypt")
                .is_empty()
        );
    }

    #[test]
    fn rejects_invalid_keychain_key_lengths_without_accessing_keychain() {
        for length in [0, 1, 31, 33, 64] {
            assert!(checked_key(&vec![7; length]).is_err());
        }
        assert!(checked_key(&[7; 32]).is_ok());
    }
}
