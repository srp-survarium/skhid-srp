//! How a man who neither searches nor fights sees, and how soon he is sure of somebody: the server's men see by these numbers unless
//! its tuning says otherwise, and the check of a mission reckons by them which ways can be crossed unnoticed.

/// The whole width of his view, degrees.
pub const CONE_DEG: f32 = 110.0;
/// So far he sees straight ahead, metres...
pub const AHEAD_M: f32 = 70.0;
/// ...and at the edge of his view, metres.
pub const EDGE_M: f32 = 15.0;
/// He is sure of a man who walks upright close to him after this, seconds...
pub const SURE_NEAR_S: f32 = 0.25;
/// ...and of one as far off as he sees after so much more.
pub const SURE_FAR_S: f32 = 3.25;
/// The factor on that time for one who crouches.
pub const CROUCHED: f32 = 1.5;
/// How fast a player walks crouched, metres a second.
pub const CROUCH_WALK_MPS: f32 = 2.65;
