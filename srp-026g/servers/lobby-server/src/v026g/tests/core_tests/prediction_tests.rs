//! The lobby actions' marks (`docs/notes/lobby-prediction.md`): the movie
//! shows a move at once and sends a mark (`3B` at `ACTION_MARK_START`)
//! after it; the mark's answer (`K1;1`) comes after the move's pushes or
//! refusal, one a mark, in order. Every lobby sign-in ends with a reset
//! (`K1;0`).

use survarium::v026g::lobby::ACTION_MARK_START;

use super::*;

/// The answers of the marks among `decoded`: each `91` at the mark's start,
/// its one row's name.
fn answers(decoded: &[Decoded]) -> Vec<String> {
    decoded
        .iter()
        .filter_map(|message| match message {
            Decoded::EloList(rows) if rows.first().is_some_and(|row| row.1 == ACTION_MARK_START) => {
                assert_eq!(rows.len(), 1);
                Some(rows[0].0.clone())
            }
            _ => None,
        })
        .collect()
}

fn mark() -> (u8, Vec<u8>) {
    request::ranking(ACTION_MARK_START, 1)
}

#[test]
fn each_mark_is_answered_after_the_requests_sent_before_it() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    world.take(alice);

    // In one go, as a burst of clicks: the pistol off the kit (done), the
    // pistol into the helmet's slot (refused: it does not fit), a request
    // the server cannot read (`47 03`, refused with the shop's text), each
    // with its mark.
    let off = request::move_item(1, 1, 18, 7, INVENTORY_SLOT, 1);
    let misfit = request::move_item(1, 1, 18, INVENTORY_SLOT, 0, 1);
    for (id, body) in [off, mark(), misfit, mark(), (0x47, vec![3, 1, 0, 0, 0, 0]), mark()] {
        world.client(alice).send(id, &body);
    }
    world.settle();
    assert_eq!(
        world.client(alice).ids,
        [0xA9, 0x89, 0x87, 0x8B, 0x91, 0x84, 0xA9, 0x89, 0x87, 0x8B, 0x91, 0x84, 0x91]
    );
    let decoded = world.take(alice);
    assert_eq!(answers(&decoded), ["K1;1", "K1;1", "K1;1"]);
    assert_eq!(world.account(alice).kits[0].slots[7], None);

    // A mark with nothing before it is answered too.
    world.ask(alice, mark());
    assert_eq!(world.client(alice).ids, [0x91]);
    assert_eq!(answers(&world.take(alice)), ["K1;1"]);
    world.assert_clean();
}

#[test]
fn every_lobby_sign_in_ends_with_a_reset_after_the_account() {
    let mut world = World::new();
    let alice = world.connect("Alice");
    let decoded = world.take(alice);
    assert_eq!(answers(&decoded), ["K1;0"]);
    let reset = decoded
        .iter()
        .position(|message| matches!(message, Decoded::EloList(rows) if rows[0].1 == ACTION_MARK_START))
        .unwrap();
    let account = decoded
        .iter()
        .position(|message| matches!(message, Decoded::Account(_)))
        .unwrap();
    assert!(account < reset);

    // Another sign-in of the same account (a reconnect makes a new link):
    // a reset again.
    let again = world.connect_session((world.ids[alice].0, world.new_session(world.ids[alice].0)));
    assert_eq!(answers(&world.take(again)), ["K1;0"]);
    world.assert_clean();
}
