//! Gemeinsames Passwort-Hashing (PBKDF2-HMAC-SHA256) für Desktop (Tauri) und Browser/iPad-PWA (WASM).
//! Funktioniert plattformunabhängig auch in unsicheren HTTP-LAN-Kontexten ohne `crypto.subtle`.
use sha2::{Digest, Sha256};

pub const DEFAULT_PBKDF2_ITERATIONS: u32 = 100_000;
const DERIVED_KEY_BYTES: usize = 32;

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    const BLOCK_SIZE: usize = 64;
    let mut k_pad = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        let hashed = Sha256::digest(key);
        k_pad[..32].copy_from_slice(&hashed);
    } else {
        k_pad[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= k_pad[i];
        opad[i] ^= k_pad[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    let outer_hash = outer.finalize();

    let mut out = [0u8; 32];
    out.copy_from_slice(&outer_hash);
    out
}

fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u32) -> [u8; DERIVED_KEY_BYTES] {
    let mut salt_block = Vec::with_capacity(salt.len() + 4);
    salt_block.extend_from_slice(salt);
    salt_block.extend_from_slice(&1u32.to_be_bytes());

    let mut u = hmac_sha256(password, &salt_block);
    let mut t = u;
    for _ in 1..iterations {
        u = hmac_sha256(password, &u);
        for (ti, ui) in t.iter_mut().zip(u.iter()) {
            *ti ^= *ui;
        }
    }
    t
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn hex_to_bytes(hex: &str) -> Result<Vec<u8>, String> {
    if hex.len() % 2 != 0 {
        return Err("Ungültige Hex-Kodierung.".into());
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    for pair in hex.as_bytes().chunks_exact(2) {
        let s = std::str::from_utf8(pair).map_err(|_| "Ungültige Hex-Zeichen.".to_string())?;
        let val = u8::from_str_radix(s, 16).map_err(|_| "Ungültige Hex-Ziffern.".to_string())?;
        out.push(val);
    }
    Ok(out)
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Hasht ein Passwort mit einem vom Aufrufer erzeugten Zufalls-Salt (`salt_bytes`, mind. 16 Bytes).
pub fn hash_password_with_salt(
    password: &str,
    salt_bytes: &[u8],
    iterations: u32,
) -> Result<String, String> {
    if password.is_empty() {
        return Err("Bitte ein Passwort eingeben.".into());
    }
    if password.len() > 256 {
        return Err("Das Passwort darf höchstens 256 Zeichen lang sein.".into());
    }
    if salt_bytes.len() < 8 {
        return Err("Ungültiger Salt.".into());
    }
    let iters = iterations.max(10_000);
    let dk = pbkdf2_hmac_sha256(password.as_bytes(), salt_bytes, iters);
    Ok(format!(
        "pbkdf2-sha256${}${}${}",
        iters,
        bytes_to_hex(salt_bytes),
        bytes_to_hex(&dk)
    ))
}

/// Hasht ein Passwort mit einem Hex-kodierten Salt (für WASM/JS-Aufrufer).
pub fn hash_password_with_hex_salt(
    password: &str,
    salt_hex: &str,
    iterations: u32,
) -> Result<String, String> {
    let salt = hex_to_bytes(salt_hex)?;
    hash_password_with_salt(password, &salt, iterations)
}

/// Prüft ein Passwort in konstanter Zeit gegen einen `pbkdf2-sha256$...`-Hash.
pub fn verify_password(password: &str, encoded: &str) -> bool {
    let parts: Vec<&str> = encoded.split('$').collect();
    if parts.len() != 4 || parts[0] != "pbkdf2-sha256" {
        return false;
    }
    let Ok(iterations) = parts[1].parse::<u32>() else {
        return false;
    };
    if iterations == 0 {
        return false;
    }
    let Ok(salt) = hex_to_bytes(parts[2]) else {
        return false;
    };
    let Ok(expected) = hex_to_bytes(parts[3]) else {
        return false;
    };
    if expected.len() != DERIVED_KEY_BYTES {
        return false;
    }
    let actual = pbkdf2_hmac_sha256(password.as_bytes(), &salt, iterations);
    ct_eq(&actual, &expected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_and_verify_roundtrip() {
        let salt = [0x11u8; 16];
        let h = hash_password_with_salt("123", &salt, 10_000).unwrap();
        assert!(h.starts_with("pbkdf2-sha256$10000$"));
        assert!(!h.contains("123"));
        assert!(verify_password("123", &h));
        assert!(!verify_password("124", &h));
        assert!(!verify_password("", &h));
    }
}
