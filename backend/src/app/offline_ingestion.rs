use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use p256::ecdsa::{Signature, VerifyingKey, signature::Verifier};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::sales::CheckoutInput;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(super) struct OfflineGrantClaims {
    pub version: u8,
    pub grant_id: Uuid,
    pub key_id: String,
    pub user_id: Uuid,
    pub device_id: Uuid,
    pub device_public_key_x: String,
    pub device_public_key_y: String,
    pub passkey_id: Uuid,
    pub credential_id: String,
    pub passkey_public_key_x: String,
    pub passkey_public_key_y: String,
    pub rp_id: String,
    pub origin: String,
    pub snapshot_id: Uuid,
    pub snapshot_payload_hash: String,
    pub issued_at: chrono::DateTime<chrono::Utc>,
    pub expires_at: chrono::DateTime<chrono::Utc>,
    pub scopes: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct OfflineGrantEnvelope {
    pub claims: OfflineGrantClaims,
    pub signature: String,
    pub signed_payload: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct OfflineSaleEvent {
    pub offline_sale_id: Uuid,
    pub payload: CheckoutInput,
    pub grant: OfflineGrantEnvelope,
    pub device_signature: String,
}

pub(super) fn verify_grant_envelope(
    envelope: &OfflineGrantEnvelope,
    verifying_key: &VerifyingKey,
    expected_key_id: &str,
) -> Result<Vec<u8>, &'static str> {
    let claims = &envelope.claims;
    if claims.version != 1
        || claims.key_id != expected_key_id
        || claims.scopes.len() != 1
        || claims.scopes[0] != "offline.sales.create"
        || claims.expires_at <= claims.issued_at
        || claims.expires_at - claims.issued_at > chrono::Duration::hours(12)
    {
        return Err("grant_claims_invalid");
    }
    let payload = URL_SAFE_NO_PAD
        .decode(&envelope.signed_payload)
        .map_err(|_| "grant_payload_invalid")?;
    let exact_claims = serde_json::to_vec(claims).map_err(|_| "grant_payload_invalid")?;
    if payload != exact_claims {
        return Err("grant_payload_mismatch");
    }
    let signature_bytes = URL_SAFE_NO_PAD
        .decode(&envelope.signature)
        .map_err(|_| "grant_signature_invalid")?;
    let signature =
        Signature::from_slice(&signature_bytes).map_err(|_| "grant_signature_invalid")?;
    verifying_key
        .verify(&payload, &signature)
        .map_err(|_| "grant_signature_invalid")?;
    Ok(payload)
}

pub(super) fn offline_sale_signing_message(
    grant_id: Uuid,
    offline_sale_id: Uuid,
    payload: &[u8],
) -> Vec<u8> {
    let payload_hash = Sha256::digest(payload);
    format!(
        "ARTTECHPOS-OFFLINE-SALE-V1\n{grant_id}\n{offline_sale_id}\n{}",
        URL_SAFE_NO_PAD.encode(payload_hash)
    )
    .into_bytes()
}

pub(super) fn verify_device_signature(
    claims: &OfflineGrantClaims,
    offline_sale_id: Uuid,
    payload: &[u8],
    signature_text: &str,
) -> Result<(), &'static str> {
    let x = URL_SAFE_NO_PAD
        .decode(&claims.device_public_key_x)
        .map_err(|_| "device_key_invalid")?;
    let y = URL_SAFE_NO_PAD
        .decode(&claims.device_public_key_y)
        .map_err(|_| "device_key_invalid")?;
    if x.len() != 32 || y.len() != 32 {
        return Err("device_key_invalid");
    }
    let mut point = Vec::with_capacity(65);
    point.push(4);
    point.extend_from_slice(&x);
    point.extend_from_slice(&y);
    let key = VerifyingKey::from_sec1_bytes(&point).map_err(|_| "device_key_invalid")?;
    let signature_bytes = URL_SAFE_NO_PAD
        .decode(signature_text)
        .map_err(|_| "device_signature_invalid")?;
    let signature =
        Signature::from_slice(&signature_bytes).map_err(|_| "device_signature_invalid")?;
    let message = offline_sale_signing_message(claims.grant_id, offline_sale_id, payload);
    key.verify(&message, &signature)
        .map_err(|_| "device_signature_invalid")
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::{SigningKey, signature::Signer};

    fn fixture_claims() -> OfflineGrantClaims {
        let now = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        OfflineGrantClaims {
            version: 1,
            grant_id: Uuid::new_v4(),
            key_id: "offline-test-v1".into(),
            user_id: Uuid::new_v4(),
            device_id: Uuid::new_v4(),
            device_public_key_x: URL_SAFE_NO_PAD.encode([7_u8; 32]),
            device_public_key_y: URL_SAFE_NO_PAD.encode([8_u8; 32]),
            passkey_id: Uuid::new_v4(),
            credential_id: URL_SAFE_NO_PAD.encode(b"credential"),
            passkey_public_key_x: URL_SAFE_NO_PAD.encode([9_u8; 32]),
            passkey_public_key_y: URL_SAFE_NO_PAD.encode([10_u8; 32]),
            rp_id: "localhost".into(),
            origin: "http://localhost:5173".into(),
            snapshot_id: Uuid::new_v4(),
            snapshot_payload_hash: URL_SAFE_NO_PAD.encode([11_u8; 32]),
            issued_at: now,
            expires_at: now + chrono::Duration::hours(12),
            scopes: vec!["offline.sales.create".into()],
        }
    }

    #[test]
    fn grant_envelope_verifies_exact_claims_and_rejects_tampering() {
        let key = SigningKey::from_slice(&[2_u8; 32]).unwrap();
        let claims = fixture_claims();
        let payload = serde_json::to_vec(&claims).unwrap();
        let signature: Signature = key.sign(&payload);
        let envelope = OfflineGrantEnvelope {
            claims,
            signature: URL_SAFE_NO_PAD.encode(signature.to_bytes()),
            signed_payload: URL_SAFE_NO_PAD.encode(&payload),
        };
        verify_grant_envelope(&envelope, key.verifying_key(), "offline-test-v1").unwrap();
        let mut tampered = envelope.clone();
        tampered.claims.scopes = vec!["offline.admin".into()];
        assert_eq!(
            verify_grant_envelope(&tampered, key.verifying_key(), "offline-test-v1"),
            Err("grant_claims_invalid")
        );
        assert_eq!(
            verify_grant_envelope(&envelope, key.verifying_key(), "rotated-key"),
            Err("grant_claims_invalid")
        );
        let mut bad_signature = envelope;
        bad_signature.signature = URL_SAFE_NO_PAD.encode([0_u8; 64]);
        assert!(
            verify_grant_envelope(&bad_signature, key.verifying_key(), "offline-test-v1").is_err()
        );
    }

    #[test]
    fn device_signature_is_bound_to_grant_event_and_payload() {
        let key = SigningKey::from_slice(&[3_u8; 32]).unwrap();
        let point = key.verifying_key().to_encoded_point(false);
        let mut claims = fixture_claims();
        claims.device_public_key_x = URL_SAFE_NO_PAD.encode(point.x().unwrap());
        claims.device_public_key_y = URL_SAFE_NO_PAD.encode(point.y().unwrap());
        let event_id = Uuid::new_v4();
        let payload = br#"{"idempotency_key":"stable"}"#;
        let message = offline_sale_signing_message(claims.grant_id, event_id, payload);
        let signature: Signature = key.sign(&message);
        let encoded = URL_SAFE_NO_PAD.encode(signature.to_bytes());
        verify_device_signature(&claims, event_id, payload, &encoded).unwrap();
        assert_eq!(
            verify_device_signature(&claims, Uuid::new_v4(), payload, &encoded),
            Err("device_signature_invalid")
        );
        assert_eq!(
            verify_device_signature(&claims, event_id, b"altered", &encoded),
            Err("device_signature_invalid")
        );
    }
    #[test]
    fn checkout_payload_json_matches_the_offline_signature_canonical_format() {
        let sale_id = Uuid::new_v4();
        let product_unit_id = Uuid::new_v4();
        let input: CheckoutInput = serde_json::from_value(serde_json::json!({
            "idempotency_key": sale_id,
            "lines": [{"product_unit_id": product_unit_id, "quantity": "1.00"}],
            "payments": [{"method": "bank_transfer", "amount": "65"}],
            "occurred_at": "2026-12-09T14:00:00.120Z"
        }))
        .unwrap();
        let value = serde_json::to_value(&input).unwrap();
        assert_eq!(
            value["occurred_at"], "2026-12-09T14:00:00.120Z",
            "Chrono preserves millisecond precision in RFC3339 serialization"
        );
        assert_eq!(
            value["payments"][0]["amount_received"],
            serde_json::Value::Null
        );
    }
}
