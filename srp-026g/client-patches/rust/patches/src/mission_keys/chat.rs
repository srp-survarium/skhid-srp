//! Whether a key may open the chat in a mission, and whether an open chat line is closed. The game opens the chat
//! at a key's press alone, never while it is held: a press that was refused stays refused until the key is let go.

use super::ListKey;

/// What of a mission takes the keys that open the chat (Enter, either one, and whatever the player bound to chat).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Claim {
    /// A scene runs or fades: from its first black until its last fade has ended.
    pub scene: bool,
    /// The talk's list takes choices: Enter chooses.
    pub list: bool,
}

impl Claim {
    /// Whether a press of the key `code`, which the game would open the chat for, opens it.
    pub fn opens_chat(self, code: u32) -> bool {
        !(self.scene || self.list && ListKey::of(code) == Some(ListKey::Confirm))
    }
}

/// Whether the chat line that is being typed is closed, nothing of it sent: a scene has the keys.
pub fn closes_chat(scene: bool, is_typing: bool) -> bool {
    scene && is_typing
}

#[cfg(test)]
mod tests {
    use super::{closes_chat, Claim};

    const ENTER: u32 = 0x1C;
    const NUMPAD_ENTER: u32 = 0x9C;
    /// A letter the player bound to chat.
    const BOUND: u32 = 0x14;

    const PLAY: Claim = Claim { scene: false, list: false };
    const LIST: Claim = Claim { scene: false, list: true };
    const SCENE: Claim = Claim { scene: true, list: false };

    #[test]
    fn no_key_opens_the_chat_in_a_scene() {
        for code in [ENTER, NUMPAD_ENTER, BOUND] {
            assert!(!SCENE.opens_chat(code), "{code:#x}");
            assert!(!Claim { scene: true, list: true }.opens_chat(code), "{code:#x}");
        }
    }

    #[test]
    fn in_the_list_enter_chooses_and_a_bound_key_still_opens_the_chat() {
        assert!(!LIST.opens_chat(ENTER));
        assert!(!LIST.opens_chat(NUMPAD_ENTER));
        assert!(LIST.opens_chat(BOUND));
    }

    #[test]
    fn after_a_scene_or_a_list_and_outside_missions_a_new_press_opens_the_chat() {
        // a scene that ended, was skipped, or whose match was left claims nothing; a player who died in a list has
        // no list, one who died in a scene is still in the scene
        for code in [ENTER, NUMPAD_ENTER, BOUND] {
            assert!(PLAY.opens_chat(code), "{code:#x}");
        }
    }

    #[test]
    fn a_scene_closes_a_line_being_typed() {
        assert!(closes_chat(true, true));
        assert!(!closes_chat(true, false));
        assert!(!closes_chat(false, true));
    }
}
