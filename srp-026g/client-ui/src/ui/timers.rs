//! Timers follow elapsed game time independent of the number of frames
//! drawn. A callback can cancel or restart itself during delivery.
use super::*;
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Token(u32);

#[derive(Clone)]
enum Action {
    Timeout(V, Vec<V>),
    Interval(V, Vec<V>),
    Timer(Id),
}

struct Task {
    deadline: Duration,
    period: Duration,
    action: Action,
}

#[derive(Default)]
pub(super) struct Clock {
    now: Duration,
    tokens: u32,
    tasks: BTreeMap<Token, Task>,
}

impl Clock {
    pub(in crate::ui) fn trace(&self, pending: &mut Vec<V>) {
        for task in self.tasks.values() {
            match &task.action {
                Action::Timer(id) => pending.push(Object(*id)),
                Action::Interval(callback, args) | Action::Timeout(callback, args) => {
                    pending.push(*callback);
                    pending.extend(args);
                }
            }
        }
    }

    fn advance(&mut self, elapsed: Duration) {
        // The timer queue advances by whole microseconds per game call.
        // Nanoseconds left by 1/60 s must not make a 500 ms player name
        // appear on frame 30 instead of frame 31.
        let step = Duration::new(elapsed.as_secs(), elapsed.subsec_micros() * 1_000);
        self.now = self.now.saturating_add(step);
    }

    fn schedule(&mut self, delay: f64, action: Action) -> Token {
        self.tokens = self.tokens.wrapping_add(1);
        let token = Token(self.tokens);
        // Zero-delay work waits for a tick. The mounted controls use the
        // timer queue's minimum interval of ten milliseconds.
        let period = Duration::from_secs_f64(delay.max(10.).min(u32::MAX as f64) / 1000.);
        self.tasks.insert(
            token,
            Task {
                deadline: self.now.saturating_add(period),
                period,
                action,
            },
        );
        token
    }

    fn find(&self, target: Id) -> Option<Token> {
        self.tasks
            .iter()
            .find_map(|(&k, t)| matches!(t.action,Action::Timer(id) if target == id).then_some(k))
    }

    /// Take a copy, then release the clock to the listener. Newly queued
    /// work starts from the current time, including a zero-delay timeout.
    fn due(&mut self) -> Option<(Token, Action)> {
        let (&token, _) = self
            .tasks
            .iter()
            .filter(|(_, t)| t.deadline < self.now)
            .min_by_key(|(_, t)| t.deadline)?;
        let task = self.tasks.get_mut(&token)?;
        let action = task.action.clone();
        if matches!(action, Action::Timeout(..)) {
            self.tasks.remove(&token);
        } else {
            task.deadline = task.deadline.saturating_add(task.period);
        }
        Some((token, action))
    }
}

impl View {
    pub(in crate::ui) fn elapsed(&self) -> Duration {
        self.timers.borrow().now
    }

    pub(in crate::ui) fn timeout(&self, op: Builtin, args: &[V]) -> Reply {
        let first = arg(args, 0);
        match op {
            Builtin::CancelTimeout | Builtin::CancelInterval => {
                let key = Token(self.int(first) as u32);
                self.timers.borrow_mut().tasks.remove(&key);
                Ok(Undefined)
            }
            Builtin::Timeout | Builtin::Interval => {
                let delay = self.number(arg(args, 1));
                let params = args.get(2..).unwrap_or_default().to_vec();
                let action = if op == Builtin::Timeout {
                    Action::Timeout(first, params)
                } else {
                    Action::Interval(first, params)
                };
                let token = self.timers.borrow_mut().schedule(delay, action);
                Ok(Number(token.0.into()))
            }
            _ => Err(Fault::Argument),
        }
    }

    pub(in crate::ui) fn running(&self, id: Id) -> bool {
        self.timers.borrow().find(id).is_some()
    }

    pub(in crate::ui) fn timer_method(&self, timer: V, method: Name) -> Reply {
        let id = timer.id().ok_or(Fault::Target)?;
        let delay = self.num(timer, "delay");
        let mut clock = self.timers.borrow_mut();
        let token = clock.find(id);
        match method {
            "start" => {
                if token.is_none() {
                    clock.schedule(delay, Action::Timer(id));
                }
            }
            "reset" | "stop" => {
                if let Some(token) = token {
                    clock.tasks.remove(&token);
                }
                if method == "reset" {
                    self.write_field(timer, "currentCount", Number(0.))?;
                }
            }
            _ => return Err(Fault::UnknownMethod),
        }
        Ok(Undefined)
    }

    fn fire(&self, token: Token, id: Id) -> Reply<()> {
        let timer = Object(id);
        let count = self.num(timer, "currentCount") + 1.;
        self.write_field(timer, "currentCount", Number(count))?;
        let limit = self.num(timer, "repeatCount");
        let last = limit > 0. && count >= limit;
        if last {
            self.timers.borrow_mut().tasks.remove(&token);
        }
        self.emit(id, self.event("TimerEvent", "timer", false, false))?;
        if last {
            self.emit(id, self.event("TimerEvent", "timerComplete", false, false))?;
        }
        Ok(())
    }

    pub(in crate::ui) fn tick_timers(&self, elapsed: Duration) -> Reply<()> {
        self.timers.borrow_mut().advance(elapsed);
        // A long pause must not starve the next input. Bound overdue work
        // and preserve the original deadlines of tasks still waiting.
        for _ in 0..1024 {
            let Some((token, action)) = self.timers.borrow_mut().due() else {
                break;
            };
            match action {
                Action::Timer(id) => self.fire(token, id)?,
                Action::Interval(callback, args) | Action::Timeout(callback, args) => {
                    self.callback_result(self.call(callback, &args))?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn name_delay_at_sixty_hz() {
        let mut clock = Clock::default();
        let pending = clock.schedule(500., Action::Timeout(Null, vec![]));
        let dt = Duration::from_secs_f64(1. / 60.);
        for _ in 0..30 {
            clock.advance(dt);
            assert!(clock.due().is_none());
        }
        clock.advance(dt);
        assert_eq!(clock.due().unwrap().0, pending);
        assert!(clock.due().is_none());
    }

    #[test]
    fn zero_delay_waits_and_intervals_keep_fractional_progress() {
        let mut clock = Clock::default();
        let first = clock.schedule(0., Action::Timeout(Null, vec![]));
        let next = clock.schedule(12.5, Action::Interval(Null, vec![]));
        assert!(clock.due().is_none());
        clock.now = Duration::from_millis(10);
        assert!(clock.due().is_none());
        clock.now = Duration::from_millis(24);
        assert_eq!(clock.due().unwrap().0, first);
        assert_eq!(clock.due().unwrap().0, next);
        assert!(clock.due().is_none());
        clock.now = Duration::from_millis(25);
        assert!(clock.due().is_none());
        clock.now += Duration::from_micros(1);
        assert_eq!(clock.due().unwrap().0, next);
        clock.tasks.remove(&next);
        assert!(clock.tasks.is_empty());
    }
}
