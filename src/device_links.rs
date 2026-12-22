//! Spotting one physical device that shows up twice, such as a headset connected by its
//! receiver and by Bluetooth at the same time, so GearDot can offer to link the two.

use std::collections::BTreeSet;

/// Model-like words in a device name: at least three characters mixing letters and digits,
/// such as "G435", "CD23" or "K20i". Brand words and plain numbers are not distinctive.
pub fn model_tokens(name: &str) -> BTreeSet<String> {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| {
            word.len() >= 3
                && word.chars().any(|c| c.is_ascii_digit())
                && word.chars().any(|c| c.is_ascii_alphabetic())
        })
        .map(str::to_ascii_lowercase)
        .collect()
}

/// Whether two names look like the same model.
pub fn same_model(left: &str, right: &str) -> bool {
    !model_tokens(left).is_disjoint(&model_tokens(right))
}

/// A stable key for a pair of device ids, in either order, for remembering a "No".
pub fn pair_key(left: &str, right: &str) -> String {
    if left <= right {
        format!("{left}|{right}")
    } else {
        format!("{right}|{left}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_headset_seen_by_receiver_and_bluetooth_matches() {
        assert!(same_model("Logitech G435", "G435 Bluetooth Gaming Headset"));
        assert!(same_model("HUAWEI MOUSE CD23", "Huawei cd23"));
    }

    #[test]
    fn brand_words_and_numbers_alone_do_not_match() {
        assert!(!same_model("Logitech G435", "Logitech G305"));
        assert!(!same_model("Wireless Mouse 2", "Wireless Keyboard 2"));
        assert!(!same_model("FreeBuds 6i", "FreeArc"));
        assert!(model_tokens("Mouse").is_empty());
    }

    #[test]
    fn pair_keys_ignore_order() {
        assert_eq!(pair_key("hid-b", "bt-a"), pair_key("bt-a", "hid-b"));
    }
}
