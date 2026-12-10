//! Vietnamese alphabetical collation, given-name sorting, and accent-insensitive search.

use std::cmp::Ordering;

/// Extracts the Vietnamese given name (last whitespace-delimited token).
pub fn given_name(full_name: &str) -> &str {
    full_name.split_whitespace().last().unwrap_or("")
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CollationKey {
    bases: Vec<u32>,
    tones: Vec<u8>,
}

impl Ord for CollationKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.bases
            .cmp(&other.bases)
            .then_with(|| self.tones.cmp(&other.tones))
    }
}

impl PartialOrd for CollationKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

// Vietnamese alphabetical order for base letters:
// a < ă < â < b < c < d < đ < e < ê < f < g < h < i < j < k < l < m < n
// < o < ô < ơ < p < q < r < s < t < u < ư < v < w < x < y < z
const RANK_A: u32 = 1;
const RANK_A_BREVE: u32 = 2; // ă
const RANK_A_CIRC: u32 = 3; // â
const RANK_B: u32 = 4;
const RANK_C: u32 = 5;
const RANK_D: u32 = 6;
const RANK_D_STROKE: u32 = 7; // đ
const RANK_E: u32 = 8;
const RANK_E_CIRC: u32 = 9; // ê
const RANK_F: u32 = 10;
const RANK_G: u32 = 11;
const RANK_H: u32 = 12;
const RANK_I: u32 = 13;
const RANK_J: u32 = 14;
const RANK_K: u32 = 15;
const RANK_L: u32 = 16;
const RANK_M: u32 = 17;
const RANK_N: u32 = 18;
const RANK_O: u32 = 19;
const RANK_O_CIRC: u32 = 20; // ô
const RANK_O_HORN: u32 = 21; // ơ
const RANK_P: u32 = 22;
const RANK_Q: u32 = 23;
const RANK_R: u32 = 24;
const RANK_S: u32 = 25;
const RANK_T: u32 = 26;
const RANK_U: u32 = 27;
const RANK_U_HORN: u32 = 28; // ư
const RANK_V: u32 = 29;
const RANK_W: u32 = 30;
const RANK_X: u32 = 31;
const RANK_Y: u32 = 32;
const RANK_Z: u32 = 33;

// Standard Vietnamese tone order: ngang < huyền < hỏi < ngã < sắc < nặng
const TONE_NONE: u8 = 0;
const TONE_GRAVE: u8 = 1; // à
const TONE_HOOK: u8 = 2; // ả
const TONE_TILDE: u8 = 3; // ã
const TONE_ACUTE: u8 = 4; // á
const TONE_DOT: u8 = 5; // ạ

fn char_rank(ch: char) -> (u32, u8) {
    match ch {
        'a' | 'A' => (RANK_A, TONE_NONE),
        'à' | 'À' => (RANK_A, TONE_GRAVE),
        'ả' | 'Ả' => (RANK_A, TONE_HOOK),
        'ã' | 'Ã' => (RANK_A, TONE_TILDE),
        'á' | 'Á' => (RANK_A, TONE_ACUTE),
        'ạ' | 'Ạ' => (RANK_A, TONE_DOT),

        'ă' | 'Ă' => (RANK_A_BREVE, TONE_NONE),
        'ằ' | 'Ằ' => (RANK_A_BREVE, TONE_GRAVE),
        'ẳ' | 'Ẳ' => (RANK_A_BREVE, TONE_HOOK),
        'ẵ' | 'Ẵ' => (RANK_A_BREVE, TONE_TILDE),
        'ắ' | 'Ắ' => (RANK_A_BREVE, TONE_ACUTE),
        'ặ' | 'Ặ' => (RANK_A_BREVE, TONE_DOT),

        'â' | 'Â' => (RANK_A_CIRC, TONE_NONE),
        'ầ' | 'Ầ' => (RANK_A_CIRC, TONE_GRAVE),
        'ẩ' | 'Ẩ' => (RANK_A_CIRC, TONE_HOOK),
        'ẫ' | 'Ẫ' => (RANK_A_CIRC, TONE_TILDE),
        'ấ' | 'Ấ' => (RANK_A_CIRC, TONE_ACUTE),
        'ậ' | 'Ậ' => (RANK_A_CIRC, TONE_DOT),

        'b' | 'B' => (RANK_B, TONE_NONE),
        'c' | 'C' => (RANK_C, TONE_NONE),
        'd' | 'D' => (RANK_D, TONE_NONE),
        'đ' | 'Đ' => (RANK_D_STROKE, TONE_NONE),

        'e' | 'E' => (RANK_E, TONE_NONE),
        'è' | 'È' => (RANK_E, TONE_GRAVE),
        'ẻ' | 'Ẻ' => (RANK_E, TONE_HOOK),
        'ẽ' | 'Ẽ' => (RANK_E, TONE_TILDE),
        'é' | 'É' => (RANK_E, TONE_ACUTE),
        'ẹ' | 'Ẹ' => (RANK_E, TONE_DOT),

        'ê' | 'Ê' => (RANK_E_CIRC, TONE_NONE),
        'ề' | 'Ề' => (RANK_E_CIRC, TONE_GRAVE),
        'ể' | 'Ể' => (RANK_E_CIRC, TONE_HOOK),
        'ễ' | 'Ễ' => (RANK_E_CIRC, TONE_TILDE),
        'ế' | 'Ế' => (RANK_E_CIRC, TONE_ACUTE),
        'ệ' | 'Ệ' => (RANK_E_CIRC, TONE_DOT),

        'f' | 'F' => (RANK_F, TONE_NONE),
        'g' | 'G' => (RANK_G, TONE_NONE),
        'h' | 'H' => (RANK_H, TONE_NONE),

        'i' | 'I' => (RANK_I, TONE_NONE),
        'ì' | 'Ì' => (RANK_I, TONE_GRAVE),
        'ỉ' | 'Ỉ' => (RANK_I, TONE_HOOK),
        'ĩ' | 'Ĩ' => (RANK_I, TONE_TILDE),
        'í' | 'Í' => (RANK_I, TONE_ACUTE),
        'ị' | 'Ị' => (RANK_I, TONE_DOT),

        'j' | 'J' => (RANK_J, TONE_NONE),
        'k' | 'K' => (RANK_K, TONE_NONE),
        'l' | 'L' => (RANK_L, TONE_NONE),
        'm' | 'M' => (RANK_M, TONE_NONE),
        'n' | 'N' => (RANK_N, TONE_NONE),

        'o' | 'O' => (RANK_O, TONE_NONE),
        'ò' | 'Ò' => (RANK_O, TONE_GRAVE),
        'ỏ' | 'Ỏ' => (RANK_O, TONE_HOOK),
        'õ' | 'Õ' => (RANK_O, TONE_TILDE),
        'ó' | 'Ó' => (RANK_O, TONE_ACUTE),
        'ọ' | 'Ọ' => (RANK_O, TONE_DOT),

        'ô' | 'Ô' => (RANK_O_CIRC, TONE_NONE),
        'ồ' | 'Ồ' => (RANK_O_CIRC, TONE_GRAVE),
        'ổ' | 'Ổ' => (RANK_O_CIRC, TONE_HOOK),
        'ỗ' | 'Ỗ' => (RANK_O_CIRC, TONE_TILDE),
        'ố' | 'Ố' => (RANK_O_CIRC, TONE_ACUTE),
        'ộ' | 'Ộ' => (RANK_O_CIRC, TONE_DOT),

        'ơ' | 'Ơ' => (RANK_O_HORN, TONE_NONE),
        'ờ' | 'Ờ' => (RANK_O_HORN, TONE_GRAVE),
        'ở' | 'Ở' => (RANK_O_HORN, TONE_HOOK),
        'ỡ' | 'Ỡ' => (RANK_O_HORN, TONE_TILDE),
        'ớ' | 'Ớ' => (RANK_O_HORN, TONE_ACUTE),
        'ợ' | 'Ợ' => (RANK_O_HORN, TONE_DOT),

        'p' | 'P' => (RANK_P, TONE_NONE),
        'q' | 'Q' => (RANK_Q, TONE_NONE),
        'r' | 'R' => (RANK_R, TONE_NONE),
        's' | 'S' => (RANK_S, TONE_NONE),
        't' | 'T' => (RANK_T, TONE_NONE),

        'u' | 'U' => (RANK_U, TONE_NONE),
        'ù' | 'Ù' => (RANK_U, TONE_GRAVE),
        'ủ' | 'Ủ' => (RANK_U, TONE_HOOK),
        'ũ' | 'Ũ' => (RANK_U, TONE_TILDE),
        'ú' | 'Ú' => (RANK_U, TONE_ACUTE),
        'ụ' | 'Ụ' => (RANK_U, TONE_DOT),

        'ư' | 'Ư' => (RANK_U_HORN, TONE_NONE),
        'ừ' | 'Ừ' => (RANK_U_HORN, TONE_GRAVE),
        'ử' | 'Ử' => (RANK_U_HORN, TONE_HOOK),
        'ữ' | 'Ữ' => (RANK_U_HORN, TONE_TILDE),
        'ứ' | 'Ứ' => (RANK_U_HORN, TONE_ACUTE),
        'ự' | 'Ự' => (RANK_U_HORN, TONE_DOT),

        'v' | 'V' => (RANK_V, TONE_NONE),
        'w' | 'W' => (RANK_W, TONE_NONE),
        'x' | 'X' => (RANK_X, TONE_NONE),

        'y' | 'Y' => (RANK_Y, TONE_NONE),
        'ỳ' | 'Ỳ' => (RANK_Y, TONE_GRAVE),
        'ỷ' | 'Ỷ' => (RANK_Y, TONE_HOOK),
        'ỹ' | 'Ỹ' => (RANK_Y, TONE_TILDE),
        'ý' | 'Ý' => (RANK_Y, TONE_ACUTE),
        'ỵ' | 'Ỵ' => (RANK_Y, TONE_DOT),

        'z' | 'Z' => (RANK_Z, TONE_NONE),

        other => {
            let lower = other.to_lowercase().next().unwrap_or(other);
            (100 + lower as u32, TONE_NONE)
        }
    }
}

fn collation_key(text: &str) -> CollationKey {
    let mut bases = Vec::with_capacity(text.len());
    let mut tones = Vec::with_capacity(text.len());
    let mut prev_was_space = true;

    for ch in text.chars() {
        // Handle NFD combining marks modifying the previous letter
        match ch {
            '\u{0306}' => {
                // Combining breve (a -> ă)
                if let Some(last) = bases.last_mut()
                    && *last == RANK_A
                {
                    *last = RANK_A_BREVE;
                }
                continue;
            }
            '\u{0302}' => {
                // Combining circumflex (a -> â, e -> ê, o -> ô)
                if let Some(last) = bases.last_mut() {
                    *last = match *last {
                        RANK_A => RANK_A_CIRC,
                        RANK_E => RANK_E_CIRC,
                        RANK_O => RANK_O_CIRC,
                        other => other,
                    };
                }
                continue;
            }
            '\u{031B}' => {
                // Combining horn (o -> ơ, u -> ư)
                if let Some(last) = bases.last_mut() {
                    *last = match *last {
                        RANK_O => RANK_O_HORN,
                        RANK_U => RANK_U_HORN,
                        other => other,
                    };
                }
                continue;
            }
            '\u{0300}' => {
                if let Some(t) = tones.last_mut() {
                    *t = TONE_GRAVE;
                }
                continue;
            }
            '\u{0309}' => {
                if let Some(t) = tones.last_mut() {
                    *t = TONE_HOOK;
                }
                continue;
            }
            '\u{0303}' => {
                if let Some(t) = tones.last_mut() {
                    *t = TONE_TILDE;
                }
                continue;
            }
            '\u{0301}' => {
                if let Some(t) = tones.last_mut() {
                    *t = TONE_ACUTE;
                }
                continue;
            }
            '\u{0323}' => {
                if let Some(t) = tones.last_mut() {
                    *t = TONE_DOT;
                }
                continue;
            }
            '\u{0300}'..='\u{036F}' => continue,
            _ => {}
        }

        if ch.is_whitespace() {
            if !prev_was_space {
                bases.push(0);
                tones.push(TONE_NONE);
                prev_was_space = true;
            }
            continue;
        }

        prev_was_space = false;
        let (base, tone) = char_rank(ch);
        bases.push(base);
        tones.push(tone);
    }

    if bases.last() == Some(&0) {
        bases.pop();
        tones.pop();
    }

    CollationKey { bases, tones }
}

/// Compares two strings using Vietnamese alphabetical collation
/// (`A < Ă < Â`, `D < Đ`, `E < Ê`, `O < Ô < Ơ`, `U < Ư`, and tone order).
pub fn compare_vietnamese_text(a: &str, b: &str) -> Ordering {
    collation_key(a)
        .cmp(&collation_key(b))
        .then_with(|| a.cmp(b))
}

/// Compares two Vietnamese personal names primarily by given name (last whitespace-delimited
/// token) and secondarily by full name, using Vietnamese alphabetical collation.
pub fn compare_vietnamese_name(a: &str, b: &str) -> Ordering {
    collation_key(given_name(a))
        .cmp(&collation_key(given_name(b)))
        .then_with(|| collation_key(a).cmp(&collation_key(b)))
        .then_with(|| a.cmp(b))
}

/// Vietnamese-diacritic-insensitive, case-insensitive folding for search matching.
pub fn fold_vi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let mapped = match ch {
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ'
            | 'ẩ' | 'ẫ' | 'ậ' | 'À' | 'Á' | 'Ả' | 'Ã' | 'Ạ' | 'Ă' | 'Ằ' | 'Ắ' | 'Ẳ' | 'Ẵ' | 'Ặ'
            | 'Â' | 'Ầ' | 'Ấ' | 'Ẩ' | 'Ẫ' | 'Ậ' => 'a',
            'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' | 'È' | 'É' | 'Ẻ'
            | 'Ẽ' | 'Ẹ' | 'Ê' | 'Ề' | 'Ế' | 'Ể' | 'Ễ' | 'Ệ' => 'e',
            'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' | 'Ì' | 'Í' | 'Ỉ' | 'Ĩ' | 'Ị' => 'i',
            'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ'
            | 'ở' | 'ỡ' | 'ợ' | 'Ò' | 'Ó' | 'Ỏ' | 'Õ' | 'Ọ' | 'Ô' | 'Ồ' | 'Ố' | 'Ổ' | 'Ỗ' | 'Ộ'
            | 'Ơ' | 'Ờ' | 'Ớ' | 'Ở' | 'Ỡ' | 'Ợ' => 'o',
            'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' | 'Ù' | 'Ú' | 'Ủ'
            | 'Ũ' | 'Ụ' | 'Ư' | 'Ừ' | 'Ứ' | 'Ử' | 'Ữ' | 'Ự' => 'u',
            'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' | 'Ỳ' | 'Ý' | 'Ỷ' | 'Ỹ' | 'Ỵ' => 'y',
            'đ' | 'Đ' => 'd',
            // Skip Unicode combining diacritical marks (for NFD inputs)
            '\u{0300}'..='\u{036F}' => continue,
            other => {
                for lc in other.to_lowercase() {
                    out.push(lc);
                }
                continue;
            }
        };
        out.push(mapped);
    }
    out
}

/// Returns true if `query` is empty or any field contains all whitespace-separated tokens of
/// `query` after Vietnamese diacritic and case folding.
pub fn matches_vi(query: &str, fields: &[&str]) -> bool {
    let q = fold_vi(query.trim());
    if q.is_empty() {
        return true;
    }
    let tokens: Vec<&str> = q.split_whitespace().collect();
    fields.iter().any(|f| {
        let folded = fold_vi(f);
        tokens.iter().all(|tok| folded.contains(tok))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_by_given_name_then_full_name() {
        let mut names = vec![
            "Nguyễn Minh Bình",
            "Phạm Thành Đạt",
            "Trần Văn An",
            "Lê Văn An",
        ];
        names.sort_by(|a, b| compare_vietnamese_name(a, b));
        assert_eq!(
            names,
            vec![
                "Lê Văn An",
                "Trần Văn An",
                "Nguyễn Minh Bình",
                "Phạm Thành Đạt",
            ]
        );
    }

    #[test]
    fn respects_vietnamese_diacritic_letter_order() {
        assert_eq!(
            compare_vietnamese_name("Lê Quốc Dũng", "Phạm Thành Đạt"),
            Ordering::Less
        );
        assert_eq!(compare_vietnamese_name("Vũ An", "Vũ Ân"), Ordering::Less);

        let mut vowels = vec!["Vũ Ân", "Vũ Ăn", "Vũ An"];
        vowels.sort_by(|a, b| compare_vietnamese_name(a, b));
        assert_eq!(vowels, vec!["Vũ An", "Vũ Ăn", "Vũ Ân"]);

        let mut e_names = vec!["Lê Êm", "Lê Em"];
        e_names.sort_by(|a, b| compare_vietnamese_name(a, b));
        assert_eq!(e_names, vec!["Lê Em", "Lê Êm"]);

        let mut o_names = vec!["Trần Ơn", "Trần Ôn", "Trần On"];
        o_names.sort_by(|a, b| compare_vietnamese_name(a, b));
        assert_eq!(o_names, vec!["Trần On", "Trần Ôn", "Trần Ơn"]);

        let mut u_names = vec!["Đỗ Ước", "Đỗ Uông"];
        u_names.sort_by(|a, b| compare_vietnamese_name(a, b));
        assert_eq!(u_names, vec!["Đỗ Uông", "Đỗ Ước"]);
    }

    #[test]
    fn respects_tone_order_and_nfd_input() {
        let mut tones = vec!["Lê Hạ", "Lê Há", "Lê Hã", "Lê Hả", "Lê Hà", "Lê Ha"];
        tones.sort_by(|a, b| compare_vietnamese_name(a, b));
        assert_eq!(
            tones,
            vec!["Lê Ha", "Lê Hà", "Lê Hả", "Lê Hã", "Lê Há", "Lê Hạ"]
        );

        // NFD "Vu\u{0303} A\u{0302}n" should equal NFC "Vũ Ân"
        let nfd_an = "Vu\u{0303} A\u{0302}n";
        assert_eq!(compare_vietnamese_name("Vũ An", nfd_an), Ordering::Less);
    }

    #[test]
    fn accent_insensitive_folding_and_matching() {
        assert_eq!(fold_vi("Phạm Thành Đạt"), "pham thanh dat");
        assert_eq!(fold_vi("Nguyễn Văn Ân"), "nguyen van an");
        assert!(matches_vi("dat", &["Phạm Thành Đạt"]));
        assert!(matches_vi("An", &["Nguyễn Văn Ân"]));
        assert!(matches_vi("Nguyen", &["Nguyễn Văn Ân"]));
        assert!(matches_vi("nguyen an", &["Nguyễn Văn Ân"]));
        assert!(!matches_vi("binh", &["Phạm Thành Đạt"]));
    }
}
