//! The page's cache of filtered images.
use crate::desktop::game::display::color::CacheKey;
use crate::desktop::game::display::filter_cache::{FilterCache, Source};
use tiny_skia::Pixmap;

/// A one pixel image.
fn pixel() -> Option<Pixmap> {
    Pixmap::new(1, 1)
}

/// A hash found is used whatever filter made it: every NaN alike.
#[test]
fn a_found_hash_is_used_as_it_is() {
    let mut cache = FilterCache::default();
    let first = cache.get_or_make((Source::Texture(0), CacheKey::of(f64::NAN)), 0.0, |_| {
        pixel()
    });
    let second = cache.get_or_make((Source::Texture(0), CacheKey::of(-f64::NAN)), 5.0, |_| None);
    assert_eq!(first, second);
    assert!(first.is_some());
}

/// A source holding more than 8 drops the images unused for a second
/// before it makes a new one.
#[test]
fn old_images_are_dropped_past_eight() {
    let mut cache = FilterCache::default();
    let mut ids = Vec::new();
    for hash in 0..9 {
        let made = cache.get_or_make(
            (Source::Texture(0), CacheKey::of(f64::from(hash))),
            0.0,
            |_| pixel(),
        );
        ids.push(made);
    }
    let _ = cache.get_or_make((Source::Texture(0), CacheKey::of(100.0)), 2000.0, |_| {
        pixel()
    });
    assert!(ids.iter().flatten().all(|id| cache.image(*id).is_none()));
}
