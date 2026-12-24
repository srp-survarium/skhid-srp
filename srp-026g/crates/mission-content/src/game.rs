/// The game's own data, as far as a mission has to fit it.
pub trait GameData {
    /// Whether it has something of this `kind` with this name: a sound, a model, a clip.
    fn has(&self, kind: &str, name: &str) -> bool;

    /// How wide the match screen draws a letter, in 1/2048 of the letters' size; None: its font lacks it.
    fn width(&self, letter: char) -> Option<u32>;
}
