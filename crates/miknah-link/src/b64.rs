use miknah_terms::form;

use crate::token::Token;

pub fn spelled(chars: &[u8]) -> Result<Vec<u8>, Token> {
    let text = std::str::from_utf8(chars).ok().filter(|s| s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')).ok_or(Token::TextAlphabet)?;
    if text.len() % 4 == 1 {
        return Err(Token::TextLength);
    }
    form::b64url_decode(text).ok_or(Token::TextTail)
}
