//! Offsets are explicitly UTF-8 bytes or UTF-16 code units, never 'characters'.
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TextError {
    #[error("范围超出文本或切断了 UTF-8 / UTF-16 字符边界")]
    InvalidBoundary,
    #[error("操作范围切断了一个字素簇，请重新选择完整字符")]
    SplitGrapheme,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub start_utf8: usize,
    pub end_utf8: usize,
    pub start_utf16: usize,
    pub end_utf16: usize,
}

pub fn utf8_to_utf16(text: &str, byte: usize) -> Result<usize, TextError> {
    if !text.is_char_boundary(byte) {
        return Err(TextError::InvalidBoundary);
    }
    Ok(text[..byte].encode_utf16().count())
}

pub fn utf16_to_utf8(text: &str, target: usize) -> Result<usize, TextError> {
    let mut units = 0;
    for (byte, ch) in text.char_indices() {
        if units == target {
            return Ok(byte);
        }
        units += ch.len_utf16();
        if units > target {
            return Err(TextError::InvalidBoundary);
        }
    }
    if units == target {
        Ok(text.len())
    } else {
        Err(TextError::InvalidBoundary)
    }
}

pub fn nfc(text: &str) -> String {
    text.nfc().collect()
}
pub fn grapheme_count(text: &str) -> usize {
    text.graphemes(true).count()
}

/// Finds canonically equivalent text and maps each result back to whole ORIGINAL graphemes.
/// Raw storage is never normalized. No width/case folding or deletion of ZWJ/IVS occurs.
pub fn find(text: &str, query: &str, limit: usize) -> Vec<Hit> {
    if query.is_empty() || limit == 0 {
        return Vec::new();
    }
    let mut normalized = String::new();
    let mut segments = Vec::new();
    let mut utf16 = 0;
    for (byte, grapheme) in text.grapheme_indices(true) {
        let start = normalized.len();
        normalized.extend(grapheme.nfc());
        let units = grapheme.encode_utf16().count();
        segments.push((
            start,
            normalized.len(),
            byte,
            byte + grapheme.len(),
            utf16,
            utf16 + units,
        ));
        utf16 += units;
    }
    let needle = nfc(query);
    let mut hits = Vec::new();
    for (start, _) in normalized.match_indices(&needle) {
        let end = start + needle.len();
        let a = segments.partition_point(|s| s.1 <= start);
        let b = segments.partition_point(|s| s.0 < end);
        if a >= b {
            continue;
        }
        let first = segments[a];
        let last = segments[b - 1];
        let hit = Hit {
            start_utf8: first.2,
            end_utf8: last.3,
            start_utf16: first.4,
            end_utf16: last.5,
        };
        if hits.last() != Some(&hit) {
            hits.push(hit);
        }
        if hits.len() >= limit {
            break;
        }
    }
    hits
}

pub fn replace(
    text: &str,
    start_utf16: usize,
    end_utf16: usize,
    replacement: &str,
) -> Result<String, TextError> {
    if start_utf16 > end_utf16 {
        return Err(TextError::InvalidBoundary);
    }
    let start = utf16_to_utf8(text, start_utf16)?;
    let end = utf16_to_utf8(text, end_utf16)?;
    let boundary =
        |index| index == text.len() || text.grapheme_indices(true).any(|(i, _)| i == index);
    if !boundary(start) || !boundary(end) {
        return Err(TextError::SplitGrapheme);
    }
    let mut result = String::with_capacity(text.len() + replacement.len());
    result.push_str(&text[..start]);
    result.push_str(replacement);
    result.push_str(&text[end..]);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn units_are_not_interchangeable() {
        let s = "a𠮷e\u{301}";
        assert_eq!(
            (
                s.len(),
                s.encode_utf16().count(),
                s.chars().count(),
                grapheme_count(s)
            ),
            (8, 5, 4, 3)
        );
        assert_eq!(utf16_to_utf8(s, 2), Err(TextError::InvalidBoundary));
        assert_eq!(utf8_to_utf16(s, 2), Err(TextError::InvalidBoundary));
        assert_eq!(utf8_to_utf16(s, 5), Ok(3));
    }

    #[test]
    fn normalization_maps_to_raw_offsets_without_rewriting() {
        let original = "𠮷 cafe\u{301} 与 café";
        let hits = find(original, "café", 10);
        assert_eq!(hits.len(), 2);
        assert_eq!(
            &original[hits[0].start_utf8..hits[0].end_utf8],
            "cafe\u{301}"
        );
        assert_eq!(hits[0].start_utf16, 3);
        assert!(original.contains("e\u{301}"));
        assert!(find("Ａ", "A", 10).is_empty());
    }

    #[test]
    fn grapheme_replacements_are_atomic() {
        for text in ["👨‍👩‍👧‍👦", "🇨🇳", "👍🏽", "禰\u{e0100}", "e\u{301}", "\r\n"]
        {
            assert_eq!(grapheme_count(text), 1, "{text}");
            assert_eq!(
                replace(text, 0, text.encode_utf16().count(), "好").unwrap(),
                "好"
            );
        }
        assert_eq!(
            replace("e\u{301}", 0, 1, "a"),
            Err(TextError::SplitGrapheme)
        );
        assert_eq!(replace("👨‍👩‍👧‍👦", 0, 2, "a"), Err(TextError::SplitGrapheme));
        assert_eq!(replace("a\0b", 1, 2, "𠮷").unwrap(), "a𠮷b");
    }

    proptest! {
        #[test]
        fn every_scalar_boundary_round_trips(chars in prop::collection::vec(any::<char>(), 0..128)) {
            let text: String = chars.into_iter().collect();
            for (byte, _) in text.char_indices().chain(std::iter::once((text.len(), '\0'))) {
                let utf16 = utf8_to_utf16(&text, byte).unwrap();
                prop_assert_eq!(utf16_to_utf8(&text, utf16).unwrap(), byte);
            }
        }
    }
}
