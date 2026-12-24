// The word that says what a pixel shows. Seen (seen.rs) reads it.

fn still_plain(still: u32, front: bool) -> u32 {
    return (SEEN_STILL_PLAIN << SEEN_KIND_SHIFT) | select(SEEN_BACK, 0u, front) | still;
}
