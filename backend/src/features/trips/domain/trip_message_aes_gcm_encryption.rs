use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit, Nonce};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::controllers::error::StandardError;

/// Process-scoped AES-256-GCM cipher for encrypting durable trip-message bodies.
#[derive(Clone)]
pub(crate) struct TripMessageCipher {
    cipher: Aes256Gcm,
}

#[derive(Deserialize, Serialize)]
struct StoredTripMessageContent {
    body: String,
    parent_message_id: Option<String>,
}

impl TripMessageCipher {
    pub(crate) fn from_environment() -> Result<Self, StandardError> {
        let encoded = std::env::var("CHAT_ENCRYPTION_KEY").map_err(|_| {
            StandardError::InternalServerError("CHAT_ENCRYPTION_KEY is required".into())
        })?;
        let key = URL_SAFE_NO_PAD.decode(encoded).map_err(|_| {
            StandardError::InternalServerError(
                "CHAT_ENCRYPTION_KEY must be base64url encoded".into(),
            )
        })?;
        let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| {
            StandardError::InternalServerError("CHAT_ENCRYPTION_KEY must decode to 32 bytes".into())
        })?;
        Ok(Self { cipher })
    }

    pub(crate) fn encrypt(
        &self,
        body: &str,
        parent_message_id: Option<&str>,
    ) -> Result<String, StandardError> {
        let nonce_source = Uuid::new_v4();
        let nonce = &nonce_source.as_bytes()[..12];
        let cleartext = serde_json::to_vec(&StoredTripMessageContent {
            body: body.into(),
            parent_message_id: parent_message_id.map(str::to_owned),
        })
        .map_err(|_| StandardError::InternalServerError("serialize trip message".into()))?;
        let encrypted = self
            .cipher
            .encrypt(Nonce::from_slice(nonce), cleartext.as_ref())
            .map_err(|_| StandardError::InternalServerError("encrypt trip message".into()))?;
        Ok(format!(
            "v1.{}.{}",
            URL_SAFE_NO_PAD.encode(nonce),
            URL_SAFE_NO_PAD.encode(encrypted)
        ))
    }

    pub(crate) fn decrypt_body(&self, value: &str) -> Result<String, StandardError> {
        let mut pieces = value.split('.');
        let (Some("v1"), Some(nonce), Some(ciphertext), None) =
            (pieces.next(), pieces.next(), pieces.next(), pieces.next())
        else {
            return Err(StandardError::InternalServerError(
                "unsupported trip message ciphertext".into(),
            ));
        };
        let nonce = URL_SAFE_NO_PAD
            .decode(nonce)
            .map_err(|_| StandardError::InternalServerError("invalid trip message nonce".into()))?;
        if nonce.len() != 12 {
            return Err(StandardError::InternalServerError(
                "invalid trip message nonce length".into(),
            ));
        }
        let ciphertext = URL_SAFE_NO_PAD.decode(ciphertext).map_err(|_| {
            StandardError::InternalServerError("invalid trip message ciphertext".into())
        })?;
        let cleartext = self
            .cipher
            .decrypt(Nonce::from_slice(&nonce), ciphertext.as_ref())
            .map_err(|_| StandardError::InternalServerError("decrypt trip message".into()))?;
        let cleartext = String::from_utf8(cleartext)
            .map_err(|_| StandardError::InternalServerError("trip message is not utf-8".into()))?;
        Ok(serde_json::from_str::<StoredTripMessageContent>(&cleartext)
            .map(|content| content.body)
            .unwrap_or(cleartext))
    }
}
