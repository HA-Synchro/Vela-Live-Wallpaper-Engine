//! Playlist rules: ordering, shuffle, single-item loop, interval bounds.

use crate::error::{ApiError, ApiResult};

pub const MIN_INTERVAL_SEC: i64 = 60;
pub const MAX_INTERVAL_SEC: i64 = 86_400;

pub fn validate_interval(interval_sec: i64) -> bool {
    (MIN_INTERVAL_SEC..=MAX_INTERVAL_SEC).contains(&interval_sec) && interval_sec % 60 == 0
}

pub fn validate_name(name: &str) -> ApiResult<String> {
    let clean = name.trim();
    if clean.is_empty() {
        return Err(ApiError::new(
            "INVALID_PLAYLIST",
            "Give the playlist a name.",
        ));
    }
    if clean.chars().count() > 80 {
        return Err(ApiError::new(
            "INVALID_PLAYLIST",
            "Keep the playlist name under 80 characters.",
        ));
    }
    Ok(clean.to_string())
}

pub fn validate_items(items: &[String]) -> ApiResult<()> {
    if items.is_empty() {
        return Err(ApiError::new(
            "INVALID_PLAYLIST",
            "Add at least one wallpaper to the playlist.",
        ));
    }
    let mut seen = std::collections::HashSet::new();
    for item in items {
        if !seen.insert(item) {
            return Err(ApiError::new(
                "INVALID_PLAYLIST",
                "Each wallpaper can appear only once in a playlist.",
            ));
        }
    }
    Ok(())
}

pub fn validate_playlist(name: &str, interval_sec: i64, items: &[String]) -> ApiResult<()> {
    validate_name(name)?;
    if !validate_interval(interval_sec) {
        return Err(ApiError::new(
            "INVALID_PLAYLIST",
            "Rotation must be between 1 minute and 24 hours.",
        ));
    }
    validate_items(items)
}

/// Next item index. Shuffle picks random item that is not the current one;
/// otherwise it steps forward and wraps. A single item always repeats.
/// `random` is a caller-supplied random value so tests are deterministic.
pub fn next_index(len: usize, current: Option<usize>, shuffle: bool, random: u64) -> usize {
    if len <= 1 {
        return 0;
    }
    if shuffle {
        let start = (random as usize) % (len - 1);
        match current {
            Some(current_index) if current_index < len => {
                if start >= current_index {
                    start + 1
                } else {
                    start
                }
            }
            _ => start,
        }
    } else {
        match current {
            Some(current_index) if current_index < len => (current_index + 1) % len,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_must_be_one_minute_to_24_hours_in_whole_minutes() {
        assert!(validate_interval(60));
        assert!(validate_interval(900));
        assert!(validate_interval(86_400));
        assert!(!validate_interval(59));
        assert!(!validate_interval(61));
        assert!(!validate_interval(86_401));
        assert!(!validate_interval(90));
        assert!(!validate_interval(-60));
    }

    #[test]
    fn playlist_validation_rules() {
        let items = vec!["a".to_string(), "b".to_string()];
        assert!(validate_playlist("Evening Flow", 900, &items).is_ok());
        assert_eq!(
            validate_playlist("  ", 900, &items).unwrap_err().code,
            "INVALID_PLAYLIST"
        );
        assert!(validate_playlist("Evening Flow", 30, &items).is_err());
        assert!(validate_playlist("Evening Flow", 900, &[]).is_err());
        let dup = vec!["a".to_string(), "a".to_string()];
        assert!(validate_playlist("Evening Flow", 900, &dup).is_err());
    }

    #[test]
    fn sequential_advance_wraps() {
        assert_eq!(next_index(3, None, false, 0), 0);
        assert_eq!(next_index(3, Some(0), false, 0), 1);
        assert_eq!(next_index(3, Some(1), false, 0), 2);
        assert_eq!(next_index(3, Some(2), false, 0), 0);
        assert_eq!(next_index(3, Some(9), false, 0), 0);
    }

    #[test]
    fn single_item_loop_repeats_forever() {
        for seed in 0..10 {
            assert_eq!(next_index(1, Some(0), false, seed), 0);
            assert_eq!(next_index(1, Some(0), true, seed), 0);
        }
    }

    #[test]
    fn empty_list_is_safe() {
        assert_eq!(next_index(0, None, false, 0), 0);
        assert_eq!(next_index(0, None, true, 0), 0);
    }

    #[test]
    fn shuffle_never_repeats_the_current_item() {
        let len = 5;
        for current in 0..len {
            for seed in 0..200u64 {
                let next = next_index(len, Some(current), true, seed);
                assert_ne!(next, current, "seed {seed} repeated item {current}");
                assert!(next < len);
            }
        }
    }

    #[test]
    fn shuffle_covers_every_other_item() {
        let len = 4;
        let mut seen = std::collections::HashSet::new();
        for seed in 0..64u64 {
            seen.insert(next_index(len, Some(1), true, seed));
        }
        assert_eq!(seen.len(), len - 1);
        assert!(!seen.contains(&1));
    }

    #[test]
    fn shuffle_without_current_starts_anywhere_valid() {
        for seed in 0..50u64 {
            let next = next_index(3, None, true, seed);
            assert!(next < 3);
        }
    }
}
