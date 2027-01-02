//! Native-independent connection phases. C and W are opaque identities supplied
//! by an adapter, never engine references. Resource epochs identify independent
//! owners; actions must be applied after releasing the machine's mutation loan.
use crate::rendezvous::{Endpoint, MatchId, SessionId};
use net_protocol::time::GameTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoginEpoch(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchEpoch(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SocketEpoch(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resources {
    pub login: LoginEpoch,
    pub peers: MatchEpoch,
    pub socket: SocketEpoch,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Connection<C> {
    pub client: C,
    pub id: MatchId,
    pub session: SessionId,
    pub resources: Resources,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Running<C, W> {
    pub connection: Connection<C>,
    pub server: Endpoint,
    pub world: W,
    pub generation: u8,
    pub resync: GameTime,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State<C, W> {
    Off,
    Opening(Connection<C>),
    Connecting {
        connection: Connection<C>,
        server: Endpoint,
    },
    Binding {
        connection: Connection<C>,
        server: Endpoint,
        world: W,
    },
    Resetting {
        connection: Connection<C>,
        server: Endpoint,
    },
    Running(Running<C, W>),
}
impl<C: Copy, W: Copy> State<C, W> {
    pub fn connection(self) -> Option<Connection<C>> {
        match self {
            Self::Off => None,
            Self::Opening(c)
            | Self::Connecting { connection: c, .. }
            | Self::Resetting { connection: c, .. }
            | Self::Binding { connection: c, .. } => Some(c),
            Self::Running(r) => Some(r.connection),
        }
    }
}
pub enum Event<C, W> {
    Begin(Connection<C>),
    Opened {
        expected: MatchEpoch,
        server: Endpoint,
    },
    Bind {
        expected: MatchEpoch,
        client: C,
        world: W,
    },
    Ready {
        expected: MatchEpoch,
        client: C,
        next: MatchEpoch,
        world: W,
        generation: u8,
        resync: GameTime,
    },
    Retire {
        expected: MatchEpoch,
    },
    Reset {
        expected: MatchEpoch,
        world: W,
    },
    ResetComplete {
        expected: MatchEpoch,
        next: Option<MatchEpoch>,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Refused,
    Accepted,
    Retire(Resources),
    Reset(Resources),
}
pub struct Machine<C, W> {
    state: State<C, W>,
}
impl<C: Copy + Eq, W: Copy + Eq> Default for Machine<C, W> {
    fn default() -> Self {
        Self::new()
    }
}
impl<C: Copy + Eq, W: Copy + Eq> Machine<C, W> {
    pub const fn new() -> Self {
        Self { state: State::Off }
    }
    pub fn snapshot(&self) -> State<C, W> {
        self.state
    }
    /// The only mutation API. Every event is defined in every state. Reset
    /// drops world identity before retiring peers; only an explicit completion
    /// can return to Connecting. Stale completions never revive a retired scope.
    pub fn transition(&mut self, event: Event<C, W>) -> Action {
        match (self.state, event) {
            (State::Off, Event::Begin(c)) => {
                self.state = State::Opening(c);
                Action::Accepted
            }
            (State::Opening(c), Event::Opened { expected, server })
                if c.resources.peers == expected =>
            {
                self.state = State::Connecting {
                    connection: c,
                    server,
                };
                Action::Accepted
            }
            (
                State::Connecting { connection, server },
                Event::Bind {
                    expected,
                    client,
                    world,
                },
            ) if connection.resources.peers == expected && connection.client == client => {
                self.state = State::Binding {
                    connection,
                    server,
                    world,
                };
                Action::Accepted
            }
            (
                State::Binding {
                    connection,
                    world: bound,
                    ..
                },
                Event::Reset { expected, world },
            ) if connection.resources.peers == expected && bound == world => {
                // Construction has no settled world to reset. Cancel it before
                // returning to a callback that might otherwise publish Ready.
                self.state = State::Off;
                Action::Retire(connection.resources)
            }
            (
                State::Binding {
                    mut connection,
                    server,
                    world: bound,
                },
                Event::Ready {
                    expected,
                    client,
                    next,
                    world,
                    generation,
                    resync,
                },
            ) if connection.resources.peers == expected
                && connection.client == client
                && next != expected
                && bound == world =>
            {
                connection.resources.peers = next;
                self.state = State::Running(Running {
                    connection,
                    server,
                    world,
                    generation,
                    resync,
                });
                Action::Accepted
            }
            (state, Event::Retire { expected }) => {
                let Some(c) = state.connection().filter(|c| c.resources.peers == expected) else {
                    return Action::Refused;
                };
                self.state = State::Off;
                Action::Retire(c.resources)
            }
            (State::Running(r), Event::Reset { expected, world })
                if r.connection.resources.peers == expected && r.world == world =>
            {
                self.state = State::Resetting {
                    connection: r.connection,
                    server: r.server,
                };
                Action::Reset(r.connection.resources)
            }
            (
                State::Resetting {
                    mut connection,
                    server,
                },
                Event::ResetComplete { expected, next },
            ) if connection.resources.peers == expected => match next {
                Some(next) if next != expected => {
                    connection.resources.peers = next;
                    self.state = State::Connecting { connection, server };
                    Action::Accepted
                }
                None => {
                    self.state = State::Off;
                    Action::Retire(connection.resources)
                }
                Some(_) => Action::Refused,
            },
            _ => Action::Refused,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn connection(epoch: u64) -> Connection<u32> {
        Connection {
            client: 7,
            id: MatchId(42),
            session: SessionId(9),
            resources: Resources {
                login: LoginEpoch(0),
                peers: MatchEpoch(epoch),
                socket: SocketEpoch(0),
            },
        }
    }
    fn server() -> Endpoint {
        Endpoint::new([127, 0, 0, 1], 1234).unwrap()
    }
    fn ready(expected: u64, next: u64) -> Event<u32, u32> {
        Event::Ready {
            expected: MatchEpoch(expected),
            client: 7,
            next: MatchEpoch(next),
            world: 8,
            generation: 255,
            resync: GameTime::from_millis(900),
        }
    }
    fn bind(expected: u64) -> Event<u32, u32> {
        Event::Bind {
            expected: MatchEpoch(expected),
            client: 7,
            world: 8,
        }
    }
    fn running() -> Machine<u32, u32> {
        let mut m = Machine::new();
        assert_eq!(m.transition(Event::Begin(connection(0))), Action::Accepted);
        assert_eq!(
            m.transition(Event::Opened {
                expected: MatchEpoch(0),
                server: server()
            }),
            Action::Accepted
        );
        assert_eq!(m.transition(bind(0)), Action::Accepted);
        assert_eq!(m.transition(ready(0, 1)), Action::Accepted);
        m
    }
    #[test]
    fn construction_reset_and_retirement_preserve_independent_resources() {
        let mut m = running();
        let resources = m.snapshot().connection().unwrap().resources;
        assert_eq!(
            m.transition(Event::Reset {
                expected: MatchEpoch(1),
                world: 8
            }),
            Action::Reset(resources)
        );
        assert!(matches!(m.snapshot(), State::Resetting { .. }));
        assert_eq!(m.transition(ready(1, 2)), Action::Refused);
        assert_eq!(
            m.transition(Event::ResetComplete {
                expected: MatchEpoch(1),
                next: Some(MatchEpoch(2))
            }),
            Action::Accepted
        );
        assert_eq!(m.transition(bind(2)), Action::Accepted);
        assert_eq!(m.transition(ready(2, 3)), Action::Accepted);
        let next = m.snapshot().connection().unwrap().resources;
        assert_eq!(
            next,
            Resources {
                peers: MatchEpoch(3),
                ..resources
            }
        );
        assert_eq!(
            m.transition(Event::Retire {
                expected: MatchEpoch(1)
            }),
            Action::Refused
        );
        assert_eq!(
            m.transition(Event::Retire {
                expected: MatchEpoch(3)
            }),
            Action::Retire(next)
        );
        assert_eq!(m.snapshot(), State::Off);
    }
    #[test]
    fn canceled_open_and_reset_cannot_revive_or_retire_a_replacement() {
        for reset in [false, true] {
            let mut m = if reset {
                running()
            } else {
                let mut m = Machine::new();
                m.transition(Event::Begin(connection(0)));
                m
            };
            let epoch = if reset { 1 } else { 0 };
            if reset {
                m.transition(Event::Reset {
                    expected: MatchEpoch(epoch),
                    world: 8,
                });
            }
            assert!(matches!(
                m.transition(Event::Retire {
                    expected: MatchEpoch(epoch)
                }),
                Action::Retire(_)
            ));
            assert_eq!(m.transition(Event::Begin(connection(7))), Action::Accepted);
            let before = m.snapshot();
            for event in [
                Event::Opened {
                    expected: MatchEpoch(epoch),
                    server: server(),
                },
                ready(epoch, 9),
                Event::ResetComplete {
                    expected: MatchEpoch(epoch),
                    next: Some(MatchEpoch(9)),
                },
                Event::Retire {
                    expected: MatchEpoch(epoch),
                },
            ] {
                assert_eq!(m.transition(event), Action::Refused);
                assert_eq!(m.snapshot(), before);
            }
        }
    }
    #[test]
    fn world_must_be_bound_before_ready_and_teardown_cancels_construction() {
        let mut m = Machine::new();
        m.transition(Event::Begin(connection(0)));
        m.transition(Event::Opened {
            expected: MatchEpoch(0),
            server: server(),
        });
        assert_eq!(m.transition(ready(0, 1)), Action::Refused);
        assert_eq!(m.transition(bind(0)), Action::Accepted);
        assert_eq!(m.transition(bind(0)), Action::Refused);
        assert_eq!(
            m.transition(Event::Reset {
                expected: MatchEpoch(0),
                world: 99
            }),
            Action::Refused
        );
        assert!(matches!(
            m.transition(Event::Reset {
                expected: MatchEpoch(0),
                world: 8
            }),
            Action::Retire(_)
        ));
        assert_eq!(m.snapshot(), State::Off);
        assert_eq!(m.transition(ready(0, 1)), Action::Refused);
    }
    #[test]
    fn invalid_events_are_total_and_do_not_mutate_any_phase() {
        let states = [
            State::Off,
            State::Opening(connection(0)),
            State::Connecting {
                connection: connection(0),
                server: server(),
            },
            State::Resetting {
                connection: connection(0),
                server: server(),
            },
            State::Binding {
                connection: connection(0),
                server: server(),
                world: 8,
            },
            running().snapshot(),
        ];
        for state in states {
            let mut m = Machine { state };
            for event in [
                Event::Opened {
                    expected: MatchEpoch(99),
                    server: server(),
                },
                bind(99),
                ready(99, 100),
                Event::Reset {
                    expected: MatchEpoch(99),
                    world: 8,
                },
                Event::Retire {
                    expected: MatchEpoch(99),
                },
                Event::ResetComplete {
                    expected: MatchEpoch(99),
                    next: None,
                },
            ] {
                assert_eq!(m.transition(event), Action::Refused);
                assert_eq!(m.snapshot(), state);
            }
        }
        let mut m = running();
        let before = m.snapshot();
        assert_eq!(m.transition(Event::Begin(connection(9))), Action::Refused);
        assert_eq!(
            m.transition(Event::Reset {
                expected: MatchEpoch(1),
                world: 9
            }),
            Action::Refused
        );
        assert_eq!(m.snapshot(), before);
    }
    #[test]
    fn failed_reset_retires_socket_and_repeated_completions_are_refused() {
        let mut m = running();
        m.transition(Event::Reset {
            expected: MatchEpoch(1),
            world: 8,
        });
        let resources = m.snapshot().connection().unwrap().resources;
        assert_eq!(
            m.transition(Event::ResetComplete {
                expected: MatchEpoch(1),
                next: Some(MatchEpoch(1))
            }),
            Action::Refused
        );
        assert_eq!(
            m.transition(Event::ResetComplete {
                expected: MatchEpoch(1),
                next: None
            }),
            Action::Retire(resources)
        );
        assert_eq!(
            m.transition(Event::ResetComplete {
                expected: MatchEpoch(1),
                next: Some(MatchEpoch(2))
            }),
            Action::Refused
        );
    }
}
