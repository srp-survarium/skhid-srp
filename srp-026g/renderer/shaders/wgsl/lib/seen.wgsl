// The word that says what a pixel shows. Seen (seen.rs) reads it.

fn still_plain(still: u32, front: bool) -> u32 {
    return (SEEN_STILL_PLAIN << SEEN_KIND_SHIFT) | select(SEEN_BACK, 0u, front) | still;
}

fn seen_kind(word: u32) -> u32 {
    return word >> SEEN_KIND_SHIFT;
}

// Of a kind that has a still model's number.
fn seen_still(word: u32) -> u32 {
    return word & (SEEN_BACK - 1u);
}

// Where nothing is drawn yet: no map has this colour.
const LOUD_ENCODED: vec3f = vec3f(1.0, 0.0, 1.0);
