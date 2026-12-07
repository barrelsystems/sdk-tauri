use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::pkcs8::DecodePublicKey;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};

use crate::updates::models::eligibility::UpdateEligibility;
use crate::updates::protocol::wire_types::CheckInResponse;

/// Verifies the raw `updateEligibility` byte string's Ed25519 signature,
/// then parses it. Any failure fails open, returning `None`.
pub fn verify_and_parse_update_eligibility(
    response: &CheckInResponse,
    public_key_pem: &str,
) -> Option<UpdateEligibility> {
    let public_key = VerifyingKey::from_public_key_pem(public_key_pem).ok()?;
    let signature_bytes = STANDARD.decode(&response.signature).ok()?;
    let signature = Signature::from_slice(&signature_bytes).ok()?;

    public_key
        .verify(response.update_eligibility.as_bytes(), &signature)
        .ok()?;

    serde_json::from_str(&response.update_eligibility).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::pkcs8::{spki::der::pem::LineEnding, EncodePublicKey};
    use ed25519_dalek::{Signer, SigningKey};

    fn keypair() -> (SigningKey, String) {
        let signing_key = SigningKey::from_bytes(&[42; 32]);

        let pem = signing_key
            .verifying_key()
            .to_public_key_pem(LineEnding::LF)
            .unwrap();

        (signing_key, pem)
    }

    fn keypair_other() -> (SigningKey, String) {
        let signing_key = SigningKey::from_bytes(&[7; 32]);

        let pem = signing_key
            .verifying_key()
            .to_public_key_pem(LineEnding::LF)
            .unwrap();

        (signing_key, pem)
    }

    fn response_signed_by(signing_key: &SigningKey, eligibility_json: &str) -> CheckInResponse {
        let signature = STANDARD.encode(signing_key.sign(eligibility_json.as_bytes()).to_bytes());

        CheckInResponse {
            protocol_version: crate::updates::protocol::wire_types::PROTOCOL_VERSION,
            update_eligibility: eligibility_json.to_string(),
            signature,
            next_public_key_pem: None,
            next_public_key_signature: None,
        }
    }

    #[test]
    fn rejects_a_key_with_another_algorithm_identifier() {
        let (signing, pem) = keypair();
        let response = response_signed_by(
            &signing,
            r#"{"type":"held","issuedAt":"x","environment":"test"}"#,
        );
        let mislabeled = pem.replace("MCowBQYDK2Vw", "MCowBQYDK2Vu");

        assert_ne!(mislabeled, pem);
        assert!(verify_and_parse_update_eligibility(&response, &mislabeled).is_none());
    }

    #[test]
    fn a_validly_signed_unrestricted_eligibility_parses() {
        let (signing_key, pem) = keypair();

        let response = response_signed_by(
            &signing_key,
            r#"{"type":"unrestricted","issuedAt":"2026-01-01T00:00:00.000Z","environment":"production"}"#,
        );

        assert_eq!(
            verify_and_parse_update_eligibility(&response, &pem),
            Some(UpdateEligibility::Unrestricted {
                issued_at: "2026-01-01T00:00:00.000Z".to_string(),
                environment: "production".to_string(),
                release_notes: None,
            })
        );
    }

    #[test]
    fn release_notes_round_trips_on_a_held_decision_without_affecting_unrestricted() {
        let (signing_key, pem) = keypair();

        let response = response_signed_by(
            &signing_key,
            r#"{"type":"held","issuedAt":"2026-01-01T00:00:00.000Z","environment":"production","releaseNotes":"Backend-authored notes."}"#,
        );

        assert_eq!(
            verify_and_parse_update_eligibility(&response, &pem),
            Some(UpdateEligibility::Held {
                issued_at: "2026-01-01T00:00:00.000Z".to_string(),
                environment: "production".to_string(),
                reason: None,
                until: None,
                release_notes: Some("Backend-authored notes.".to_string()),
            })
        );
    }

    #[test]
    fn release_notes_is_absent_rather_than_synthesized_when_the_decision_carries_none() {
        let (signing_key, pem) = keypair();

        let response = response_signed_by(
            &signing_key,
            r#"{"type":"eligible","issuedAt":"2026-01-01T00:00:00.000Z","environment":"production"}"#,
        );

        let parsed = verify_and_parse_update_eligibility(&response, &pem);

        assert_eq!(
            parsed,
            Some(UpdateEligibility::Eligible {
                issued_at: "2026-01-01T00:00:00.000Z".to_string(),
                environment: "production".to_string(),
                priority: None,
                release_notes: None,
            })
        );
    }

    #[test]
    fn an_eligibility_signed_by_a_different_key_than_the_one_verified_against_is_rejected() {
        let (signing_key, _) = keypair();
        let (_, other_pem) = keypair_other();

        let response = response_signed_by(
            &signing_key,
            r#"{"type":"unrestricted","issuedAt":"2026-01-01T00:00:00.000Z","environment":"production"}"#,
        );

        assert_eq!(
            verify_and_parse_update_eligibility(&response, &other_pem),
            None
        );
    }

    #[test]
    fn a_tampered_eligibility_body_fails_verification_even_with_a_structurally_valid_signature() {
        let (signing_key, pem) = keypair();

        let mut response = response_signed_by(
            &signing_key,
            r#"{"type":"unrestricted","issuedAt":"2026-01-01T00:00:00.000Z","environment":"production"}"#,
        );

        response.update_eligibility = r#"{"type":"unrestricted","issuedAt":"2099-01-01T00:00:00.000Z","environment":"production"}"#
            .to_string();

        assert_eq!(verify_and_parse_update_eligibility(&response, &pem), None);
    }

    #[test]
    fn malformed_eligibility_json_fails_open_even_when_the_signature_is_valid() {
        let (signing_key, pem) = keypair();
        let response = response_signed_by(&signing_key, "not json");

        assert_eq!(verify_and_parse_update_eligibility(&response, &pem), None);
    }
}
