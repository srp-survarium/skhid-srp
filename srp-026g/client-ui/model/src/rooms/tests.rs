use super::Action::{Ignore, Refresh, Send};
use super::*;
// As the panels use them: a room is made with an object of the view.
type Action = super::Action;
type Requests = super::Requests;
const ZERO: Duration = Duration::ZERO;

fn join() -> Event {
    Event::Join(Join {
        key: Key::new(13).unwrap(),
        seat: Seat::Join,
        pin: Pin::parse("0042"),
    })
}

fn offer() -> Event {
    Event::Offer(Offer::parse(OFFER + 13, "S1;O;13;0;0;0;1;0;0").unwrap())
}

fn receipt() -> Event {
    Event::Acknowledged(PinReceipt::parse(PIN, "S1;K;1").unwrap())
}

#[test]
fn the_next_step_belongs_to_the_click() {
    let requests = Requests::default();
    let send = |event| requests.dispatch(event, ZERO);
    assert!(send(join()) == Send(OFFER + 13));
    assert!(send(join()) == Ignore);
    assert!(send(receipt()) == Ignore);
    let stale = Offer::parse(OFFER + 9, "S1;O;9;0;0;1;1;0;0").unwrap();
    assert!(send(Event::Offer(stale)) == Ignore);
    assert!(send(Event::State(Report::Unchanged)) == Ignore);
    assert!(send(offer()) == Send(PIN + 42));
    assert!(requests.waiting_for_pin());
    assert!(send(offer()) == Ignore);
    assert!(send(join()) == Ignore);
    assert!(send(Event::State(Report::Unchanged)) == Ignore);
    assert!(send(receipt()) == Send(JOIN + 13));
    assert!(!requests.waiting_for_pin());
    assert!(send(receipt()) == Ignore);
    assert!(send(Event::State(Report::Unchanged)) == Ignore);
    assert!(send(join()) == Ignore);
    assert!(send(Event::State(Report::Refused)) == Refresh);
    assert!(send(join()) == Send(OFFER + 13));
}

#[test]
fn cancellation_timeout_and_sign_out_do_not_resume_a_join() {
    for cancel in [
        Event::Cancel,
        Event::State(Report::MembershipChanged),
        Event::Tick,
    ] {
        for awaiting_pin in [false, true] {
            let r = Requests::default();
            r.dispatch(join(), ZERO);
            if awaiting_pin {
                r.dispatch(offer(), ZERO);
            }
            let now = if cancel == Event::Tick { TIMEOUT } else { ZERO };
            assert!(r.dispatch(cancel, now) == Refresh);
            assert!(r.dispatch(offer(), now) == Ignore);
            assert!(r.dispatch(receipt(), now) == Ignore);
            assert!(r.dispatch(join(), now) == Send(OFFER + 13));
            r.reset();
            assert!(r.dispatch(offer(), now) == Ignore);
        }
    }
    // The timer may not have had a chance to fire yet.
    let r = Requests::default();
    r.dispatch(join(), ZERO);
    assert!(r.dispatch(offer(), TIMEOUT) == Refresh);
    r.dispatch(join(), TIMEOUT);
    assert!(r.dispatch(offer(), TIMEOUT) == Send(PIN + 42));
    assert!(r.dispatch(receipt(), TIMEOUT * 2) == Refresh);
}

#[test]
fn leave_can_supersede_start_and_is_sent_once() {
    let r = Requests::default();
    let send = |command| r.dispatch(Event::Command(command), ZERO);
    assert!(send(Command::Start) == Send(FIRST + 41));
    assert!(send(Command::Start) == Ignore);
    assert!(send(Command::Leave) == Send(FIRST + 2));
    assert!(send(Command::Leave) == Ignore);
    assert!(r.asking_play(ZERO));
    assert!(r.dispatch(Event::State(Report::MembershipChanged), ZERO) == Refresh);
    assert!(!r.asking_play(ZERO));
}

#[test]
fn creating_is_committed_before_back_and_only_an_owner_can_start() {
    let r = Requests::default();
    let form = Creation::Start(crate::Id(100));
    let send = |e| r.dispatch(e, ZERO);
    assert!(send(Event::Create(form)) == Action::Create);
    assert!(send(Event::Cancel) == Ignore);
    assert!(send(Event::State(Report::Unchanged)) == Ignore);
    assert!(send(Event::Create(form)) == Ignore);
    let mut roots = vec![];
    r.trace(&mut roots);
    assert_eq!(roots, [crate::Value::Object(form.form())]);
    assert!(send(Event::State(Report::NewOwner)) == Action::Created(form));
    assert!(send(Event::State(Report::NewOwner)) == Ignore);
    roots.clear();
    r.trace(&mut roots);
    assert!(roots.is_empty());
    send(Event::Create(form));
    assert!(send(Event::State(Report::MembershipChanged)) == Refresh);
    assert!(send(Event::State(Report::NewOwner)) == Ignore);
}

#[test]
fn play_can_offer_another_room_and_never_switches_before_the_click() {
    let r = Requests::default();
    let alternate = Event::Offer(Offer::parse(OFFER, "S1;O;19;2;3;7;9;8;3;6").unwrap());
    assert!(r.dispatch(Event::Play(Origin::OpenedByPlay), ZERO) == Send(OFFER));
    assert!(r.asking_play(ZERO));
    let Action::Show(s) = r.dispatch(alternate, ZERO) else {
        panic!()
    };
    assert_eq!(
        s.alternative,
        Alternative::Other {
            key: Key(19),
            seat: Seat::Queue,
            players: 6
        }
    );
    assert!(!r.asking_play(ZERO));
    assert!(r.dispatch(Event::Tick, TIMEOUT * 4) == Ignore);
    assert!(r.dispatch(Event::Switch, TIMEOUT * 4) == Send(PRESET + 200_000 + 19));
    assert!(r.dispatch(Event::Switch, TIMEOUT * 4) == Ignore);
    assert!(r.dispatch(Event::State(Report::KitRefused), TIMEOUT * 4) == Refresh);
    assert!(r.dispatch(Event::Play(Origin::Browsing), TIMEOUT * 4) == Send(OFFER));
    r.dispatch(alternate, TIMEOUT * 4);
    assert!(r.dispatch(Event::AsIs, TIMEOUT * 4) == Send(PLAY));
}

#[test]
fn a_refused_play_only_closes_the_window_it_opened() {
    for (origin, effect) in [
        (Origin::OpenedByPlay, Action::Close),
        (Origin::Browsing, Refresh),
    ] {
        let r = Requests::default();
        r.dispatch(Event::Play(origin), ZERO);
        let empty = Offer::parse(OFFER, "S1;O;0;0;0;0;1;0;0").unwrap();
        assert!(r.dispatch(Event::Offer(empty), ZERO) == Send(PLAY));
        assert!(r.dispatch(Event::State(Report::Unchanged), ZERO) == Ignore);
        assert!(r.dispatch(Event::State(Report::KitRefused), ZERO) == effect);
    }
}

#[test]
fn reject_crossed_addresses_bad_pins_and_bad_offers() {
    for invalid in ["123", "12345", "-123", "42zz", "١٢"] {
        assert!(Pin::parse(invalid).is_none());
    }
    assert!(PinReceipt::parse(PIN, "S1;K;0").is_none());
    assert!(PinReceipt::parse(PIN + 1, "S1;K;1").is_none());
    assert!(PinReceipt::parse(PIN, "S1;B;1").is_none());
    for row in [
        "S1;O;14;0;0;0;0;0;0",
        "S1;O;13;0",
        "S1;O;13;0;0;0;0;0;3;2",
        "S1;O;13;2;6;1;1;1;0",
        "S1;O;13;6;1;1;1;1;0",
        "S1;O;13;2;0;0;0;0;0",
    ] {
        assert!(Offer::parse(OFFER + 13, row).is_none());
    }
}
