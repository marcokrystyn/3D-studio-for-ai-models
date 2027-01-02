//! Offline licence: a JWT signed with Ed25519. Nothing here touches the network.

use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD as B64;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Public key set while building the release, 32 bytes in base64url.
const PUBLIC_KEY: Option<&str> = option_env!("APPAREL_STUDIO_PUBLIC_KEY");

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Claims {
    pub email: String,
    pub tier: String,
    /// Unix time in seconds.
    pub expires: u64,
    #[serde(default)]
    pub pack_ids: Vec<String>,
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum Error {
    #[error("the licence file is damaged")]
    Damaged,
    #[error("the licence was not issued for this application")]
    Signature,
    #[error("the licence has expired")]
    Expired,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Status {
    /// The build has no public key, so licences are not used at all.
    Unused,
    Missing,
    Valid {
        #[serde(flatten)]
        claims: Claims,
    },
    Invalid {
        reason: String,
    },
}

pub fn key(text: &str) -> Option<VerifyingKey> {
    VerifyingKey::from_bytes(&B64.decode(text.trim()).ok()?.try_into().ok()?).ok()
}

pub fn verify(token: &str, key: &VerifyingKey, now: u64) -> Result<Claims, Error> {
    let (signed, signature) = token.trim().rsplit_once('.').ok_or(Error::Damaged)?;
    let (header, payload) = signed.split_once('.').ok_or(Error::Damaged)?;
    let decode = |s: &str| B64.decode(s).map_err(|_| Error::Damaged);
    let header: serde_json::Value = serde_json::from_slice(&decode(header)?).map_err(|_| Error::Damaged)?;
    // The algorithm is fixed. A token must not be able to choose a weaker one.
    if header["alg"] != "EdDSA" {
        return Err(Error::Signature);
    }
    let signature = Signature::from_slice(&decode(signature)?).map_err(|_| Error::Damaged)?;
    key.verify_strict(signed.as_bytes(), &signature).map_err(|_| Error::Signature)?;
    let claims: Claims = serde_json::from_slice(&decode(payload)?).map_err(|_| Error::Damaged)?;
    if claims.expires <= now { Err(Error::Expired) } else { Ok(claims) }
}

pub fn status(file: &Path) -> Status {
    let Some(key) = PUBLIC_KEY.and_then(key) else {
        return Status::Unused;
    };
    let Ok(token) = std::fs::read_to_string(file) else {
        return Status::Missing;
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    match verify(&token, &key, now) {
        Ok(claims) => Status::Valid { claims },
        Err(e) => Status::Invalid { reason: e.to_string() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn token(key: &SigningKey, header: &str, expires: u64) -> String {
        let claims = Claims {
            email: "a@example.com".into(),
            tier: "pro".into(),
            expires,
            pack_ids: vec!["apparel-tee".into()],
        };
        let signed = format!("{}.{}", B64.encode(header), B64.encode(serde_json::to_vec(&claims).unwrap()));
        let s = key.sign(signed.as_bytes());
        format!("{signed}.{}", B64.encode(s.to_bytes()))
    }

    const HEADER: &str = r#"{"alg":"EdDSA","typ":"JWT"}"#;

    #[test]
    fn accepts_a_valid_licence() {
        let k = SigningKey::from_bytes(&[1; 32]);
        let c = verify(&token(&k, HEADER, 200), &k.verifying_key(), 100).unwrap();
        assert_eq!((c.tier.as_str(), c.pack_ids.len()), ("pro", 1));
        assert_eq!(key(&B64.encode(k.verifying_key().as_bytes())), Some(k.verifying_key()));
    }

    #[test]
    fn rejects_expired_foreign_and_changed_licences() {
        let (k, other) = (SigningKey::from_bytes(&[1; 32]), SigningKey::from_bytes(&[2; 32]));
        let good = token(&k, HEADER, 200);
        assert_eq!(verify(&good, &k.verifying_key(), 200), Err(Error::Expired));
        assert_eq!(verify(&good, &other.verifying_key(), 100), Err(Error::Signature));
        assert_eq!(
            verify(&token(&k, r#"{"alg":"none"}"#, 200), &k.verifying_key(), 100),
            Err(Error::Signature)
        );
        let mut parts: Vec<&str> = good.split('.').collect();
        let forged = B64.encode(r#"{"email":"b","tier":"max","expires":999}"#);
        parts[1] = &forged;
        assert_eq!(verify(&parts.join("."), &k.verifying_key(), 100), Err(Error::Signature));
        assert_eq!(verify("nonsense", &k.verifying_key(), 100), Err(Error::Damaged));
    }
}
