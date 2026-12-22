//! Signature check with `minisign-verify`: prehashed and legacy, the trusted comment included.

use std::io::Read;

use base64::Engine;
use minisign_verify::{Error, PublicKey, Signature};

/// `public_key`: content of the .pub file or only its base64 line. `signature`: the .minisig text, or that text in
/// base64 as it stands in the manifest. Anything unreadable is simply not a valid signature.
pub(super) fn verify(public_key: &str, signature: &str, mut file: impl Read) -> bool {
    let (Some(key), Some(signature)) = (read_key(public_key), read_signature(signature)) else { return false };
    let mut buffer = vec![0; 1 << 16];
    match key.verify_stream(&signature) {
        Ok(mut verifier) => loop {
            match file.read(&mut buffer) {
                Ok(0) => return verifier.finalize().is_ok(),
                Ok(n) => verifier.update(&buffer[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return false,
            }
        },
        // Legacy signatures cover the file itself, so it has to be in memory.
        Err(Error::UnsupportedLegacyMode) => {
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).is_ok() && key.verify(&bytes, &signature, true).is_ok()
        }
        Err(_) => false,
    }
}

fn read_key(text: &str) -> Option<PublicKey> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with("untrusted comment:"))?;
    PublicKey::from_base64(line).ok()
}

fn read_signature(text: &str) -> Option<Signature> {
    let text = text.trim();
    if text.starts_with("untrusted comment:") {
        return Signature::decode(text).ok();
    }
    let decoded = base64::engine::general_purpose::STANDARD.decode(text).ok()?;
    Signature::decode(std::str::from_utf8(&decoded).ok()?.trim()).ok()
}

#[cfg(test)]
mod tests {
    use base64::engine::general_purpose::STANDARD;

    use super::*;
    use crate::testkit::TestKey;

    const PACKAGE: &[u8] = b"MZ fake Talivio installer payload";

    #[test]
    fn prehashed_and_legacy_signatures_verify() {
        let key = TestKey::new(1);
        assert!(verify(&key.public_key(), &key.sign(PACKAGE), PACKAGE));
        assert!(verify(&key.public_key(), &key.sign_legacy(PACKAGE), PACKAGE));
    }

    #[test]
    fn a_base64_wrapped_signature_crlf_lines_and_a_bare_public_key_work() {
        let key = TestKey::new(1);
        let text = key.sign(PACKAGE);
        assert!(verify(&key.public_key(), &STANDARD.encode(&text), PACKAGE));
        assert!(verify(&key.public_key(), &text.replace('\n', "\r\n"), PACKAGE));
        assert!(verify(key.public_key().lines().nth(1).unwrap(), &text, PACKAGE));
    }

    /// 0.3.x accepted this; the signing tool never writes it, and it has no trusted comment to check.
    #[test]
    fn a_bare_signature_line_is_refused() {
        let key = TestKey::new(1);
        assert!(!verify(&key.public_key(), key.sign(PACKAGE).lines().nth(1).unwrap(), PACKAGE));
    }

    #[test]
    fn one_changed_byte_fails() {
        let key = TestKey::new(1);
        let mut tampered = PACKAGE.to_vec();
        *tampered.last_mut().unwrap() ^= 1;
        assert!(!verify(&key.public_key(), &key.sign(PACKAGE), &tampered[..]));
        assert!(!verify(&key.public_key(), &key.sign_legacy(PACKAGE), &tampered[..]));
    }

    #[test]
    fn a_signature_from_another_key_fails_even_with_the_same_key_id() {
        let ours = TestKey::new(1);
        assert!(!verify(&ours.public_key(), &TestKey::new(2).sign(PACKAGE), PACKAGE));
        assert!(!verify(&ours.public_key(), &TestKey::new(2).with_id_of(&ours).sign(PACKAGE), PACKAGE));
    }

    #[test]
    fn a_tampered_trusted_comment_fails() {
        let key = TestKey::new(1);
        let signature = key.sign(PACKAGE).replace("file:test-setup.exe", "file:other.exe");
        assert!(!verify(&key.public_key(), &signature, PACKAGE));
    }

    #[test]
    fn garbage_fails_without_a_panic() {
        let key = TestKey::new(1);
        for signature in ["", "not base64 !!", "RWQ=", "untrusted comment: x", "untrusted comment: x\nRWQ=\ntrusted comment: \n"] {
            assert!(!verify(&key.public_key(), signature, PACKAGE), "{signature}");
        }
        assert!(!verify("", &key.sign(PACKAGE), PACKAGE));
    }

    // Made by the Talivio desktop kit (the code that signs real releases) with a key that was thrown away.
    const KIT_PAYLOAD: &[u8] = b"Talivio desktop standard cross-check fixture\n";
    const KIT_KEY: &str = "RWRGxjMAfa80P0Vv+RVZ7rN7UINZahbJMWhrPxVarb0urulwZoVIZpiG";
    const KIT_SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIFRhbGl2aW8gZGVza3RvcCB1cGRhdGUga2V5ClJVUkd4ak1BZmE4MFA3UHBEUDBCL0tkNXFKQ1NHZHpWaXdJMm1rSEdBaFFOcXJhWEh3a216Z3dlYnVmakdINDFJbDhqb0EzM1MrWXhkUE0rWDNXaUtPR2psSnc0VFZVc0pRYz0KdHJ1c3RlZCBjb21tZW50OiB0aW1lc3RhbXA6MTc2NTAwMDAwMAlmaWxlOnBheWxvYWQuYmluCXByZWhhc2hlZAprd29rZFZWOFE4c29iTm4yRW96c3ZVR3NtZG50NUR0SFRYLy9GVTd1a1NoNkhhREJRckNSZ2poNzVLdVFhdFpMdGZwa1BLUm1BTWtrVmt1Z09mLzZDQT09Cg==";

    #[test]
    fn a_kit_signed_payload_verifies_and_nothing_else_does() {
        assert!(verify(KIT_KEY, KIT_SIGNATURE, KIT_PAYLOAD));
        assert!(!verify(KIT_KEY, KIT_SIGNATURE, &b"Talivio desktop standard cross-check fixture!"[..]));
        assert!(!verify(crate::app::UPDATE_PUBLIC_KEY, KIT_SIGNATURE, KIT_PAYLOAD));
    }

    #[test]
    fn the_real_update_key_is_readable() {
        assert!(read_key(crate::app::UPDATE_PUBLIC_KEY).is_some());
    }
}
