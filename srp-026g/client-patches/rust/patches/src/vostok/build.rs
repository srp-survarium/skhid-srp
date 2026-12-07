//! What a build made for another server than Skhid's has of its own
//! (docs/notes/weapon-lab.md, "The balance exe"): values patch_026g.py writes
//! into the image, each a static of ours with the players' build's value in
//! every build it does not change (the self-test checks the default build).
//!
//! - [`SRP_SIGN_IN_KEY`]: the login server's public key of the sign-in cipher
//!   (`--sign-in-key=`): a server with a key of its own takes only a game built
//!   with that key's public half.
//! - [`SRP_USER_FOLDER`]: the folder in Documents the game keeps its settings,
//!   logs and crash reports in (`--user-folder=`), so a second exe beside the
//!   players' never writes the players' `user.cfg`. The exe's own code reads
//!   it: patch_026g.py makes `engine_world::get_user_data_directory` (0x18BD0)
//!   take this text where it took the product's name (0x18C61).

use sign_in_cipher::{ServerPublicKey, SKHID};

/// The login server's public key: Skhid's unless the build names another.
#[unsafe(no_mangle)]
pub static SRP_SIGN_IN_KEY: [u8; 32] = SKHID.0;

/// The user folder's name, NUL-terminated: the game's own unless the build
/// names another. Read by the exe's code only (see the module's notes).
#[used]
#[unsafe(no_mangle)]
pub static SRP_USER_FOLDER: [u8; USER_FOLDER_ROOM] = user_folder(b"survarium");

/// The room of [`SRP_USER_FOLDER`], its NUL included.
pub const USER_FOLDER_ROOM: usize = 32;

const fn user_folder(name: &[u8]) -> [u8; USER_FOLDER_ROOM] {
    let mut text = [0; USER_FOLDER_ROOM];
    let mut i = 0;
    while i < name.len() {
        text[i] = name[i];
        i += 1;
    }
    text
}

/// The public key of the login server this build signs in to.
pub fn sign_in_key() -> ServerPublicKey {
    // SAFETY: a static of ours; patch_026g.py writes it in the image only, so
    // the read is of the image's bytes, not the compiler's constant.
    ServerPublicKey(unsafe { core::ptr::read_volatile(&raw const SRP_SIGN_IN_KEY) })
}
