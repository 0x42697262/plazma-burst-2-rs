//! The page's cache of filtered images (`SpriteSheets.filtered_version`):
//! each source image keeps a `Map` from a filter's hash to the image drawn
//! through that filter, with the time it was last used. A hash found is
//! used as it is, whatever filter made it; a new one first drops, where
//! the map holds more than 8, every image unused for a second, then draws
//! the image through the filter. A color transform and then a color
//! matrix filter chain: the matrix's map is the transformed image's own.
use crate::desktop::game::display::color::CacheKey;
use tiny_skia::Pixmap;

/// The most images a source keeps before it drops the old ones.
const KEPT: usize = 8;

/// How long an image stays unused before it may be dropped, in
/// milliseconds.
const UNUSED: f64 = 1000.0;

/// A source image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    /// A texture of the stage.
    Texture(usize),
    /// A filtered image of the cache, by its id.
    Filtered(u64),
}

/// One filtered image.
#[derive(Debug)]
struct Entry {
    /// Its id, as a source.
    id: u64,
    /// The image it was made from.
    source: Source,
    /// The filter's hash.
    key: CacheKey,
    /// The filtered image.
    image: Pixmap,
    /// When it was last used.
    used: f64,
}

/// The filtered images of every source.
#[derive(Debug, Default)]
pub(crate) struct FilterCache {
    /// The images, in the order they were made.
    entries: Vec<Entry>,
    /// The next id.
    next: u64,
}

impl FilterCache {
    /// The id of the image `source` gives under the filter of hash `key`
    /// at `time`: the kept one, or one `make` draws (`None` where it
    /// throws), after dropping the old ones where the source holds more
    /// than 8.
    pub(crate) fn get_or_make(
        &mut self,
        (source, key): (Source, CacheKey),
        time: f64,
        make: impl FnOnce(&Self) -> Option<Pixmap>,
    ) -> Option<u64> {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.source == source && entry.key == key)
        {
            entry.used = time;
            return Some(entry.id);
        }
        let held = self
            .entries
            .iter()
            .filter(|entry| entry.source == source)
            .count();
        if held > KEPT {
            let dropped: Vec<u64> = self
                .entries
                .iter()
                .filter(|entry| entry.source == source && entry.used < time - UNUSED)
                .map(|entry| entry.id)
                .collect();
            self.entries.retain(|entry| {
                !dropped.contains(&entry.id)
                    && !matches!(entry.source, Source::Filtered(id) if dropped.contains(&id))
            });
        }
        let image = make(self)?;
        let id = self.next;
        self.next += 1;
        self.entries.push(Entry {
            id,
            source,
            key,
            image,
            used: time,
        });
        Some(id)
    }

    /// The filtered image `id`.
    pub(crate) fn image(&self, id: u64) -> Option<&Pixmap> {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| &entry.image)
    }
}

#[cfg(test)]
mod tests;
