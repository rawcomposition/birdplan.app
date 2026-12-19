use rand::RngExt;

const NANO_ID_ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
const SESSION_ALPHABET: &[u8] = b"abcdefghijkmnpqrstuvwxyz23456789";

pub const ID_LENGTH: usize = 16;

pub fn nano_id_with_length(length: usize) -> String {
    let mut rng = rand::rng();
    (0..length)
        .map(|_| NANO_ID_ALPHABET[rng.random_range(0..NANO_ID_ALPHABET.len())] as char)
        .collect()
}

pub fn nano_id() -> String {
    nano_id_with_length(ID_LENGTH)
}

pub fn secure_random_string() -> String {
    let mut bytes = [0u8; 24];
    rand::fill(&mut bytes);
    bytes
        .iter()
        .map(|byte| SESSION_ALPHABET[(byte >> 3) as usize] as char)
        .collect()
}

pub fn is_client_id(value: &str) -> bool {
    value.len() == ID_LENGTH && value.bytes().all(|b| b.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nano_ids_use_the_alphabet() {
        let id = nano_id();
        assert!(is_client_id(&id));
        assert_eq!(nano_id_with_length(40).len(), 40);
    }

    #[test]
    fn session_strings_use_the_session_alphabet() {
        let value = secure_random_string();
        assert_eq!(value.len(), 24);
        assert!(value.bytes().all(|b| SESSION_ALPHABET.contains(&b)));
    }
}
