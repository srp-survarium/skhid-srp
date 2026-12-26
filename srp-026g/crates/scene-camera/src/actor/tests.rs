use mission_rule::PointRow;

use super::*;

/// A man on open ground who turns and walks as his input says, and speeds up and stops as a body does.
struct Man {
    feet: Vec3,
    yaw: f32,
    up: f32,
    speed: f32,
}

impl Man {
    const TOP: f32 = 1.4;

    fn new(x: f32, z: f32, yaw: f32) -> Man {
        Man { feet: Vec3::new(x, 0.0, z), yaw, up: 0.0, speed: 0.0 }
    }

    fn body(&self) -> Body {
        let (sin, cos) = self.up.sin_cos();
        Body { feet: self.feet, ahead: level(self.yaw) * cos + Vec3::Y * sin }
    }

    fn frame(&mut self, steer: Steer, ms: u32) {
        let seconds = ms as f32 / 1000.0;
        self.yaw += steer.yaw;
        self.up -= steer.pitch * PITCH_UNIT;
        let wanted = if steer.forward { Man::TOP } else { 0.0 };
        self.speed += (wanted - self.speed).clamp(-30.0 * seconds, 30.0 * seconds);
        self.feet += level(self.yaw) * (self.speed * seconds);
    }
}

fn walk() -> Aim {
    Aim::Walk(PointRow::new(1).unwrap())
}

#[test]
fn he_walks_to_the_point_and_stands_turned_as_it_is() {
    for ms in [20, 25] {
        for (x, z, yaw) in [(0.0, -6.0, 0.0), (3.0, 3.0, 2.0), (-0.5, 0.1, -3.0), (5.0, -0.3, 1.6)] {
            let mut man = Man::new(x, z, yaw);
            let mark = Mark { position: Vec3::new(0.3, 0.0, 0.4), yaw: 2.5 };
            let mut walker = Walker::default();
            let mut presses = Vec::new();
            for _ in 0..12_000 / ms {
                let steer = walker.steer(walk(), Some(mark), man.body(), ms);
                presses.push(steer.forward);
                man.frame(steer, ms);
            }
            let off = (mark.position - man.feet).length();
            assert!(off < 0.45, "{ms} {x} {z}: {off}");
            assert!(heading_left(man.body().ahead, level(mark.yaw)).abs() < 0.02, "{ms} {x} {z}");
            // no step to and fro once he is there
            assert!(!presses[presses.len() / 2..].contains(&true), "{ms} {x} {z}");
        }
    }
}

#[test]
fn an_input_that_is_late_neither_circles_the_point_nor_tips_the_look() {
    for (ms, late_ms) in [(20, 100), (25, 100)] {
        for (x, z, yaw) in [(0.0, -2.7, 0.0), (0.9, -0.4, 2.0), (-0.6, 0.5, -3.0), (4.0, 3.0, 1.0), (0.3, 2.0, 0.0)] {
            let mut man = Man::new(x, z, yaw);
            man.up = -0.4;
            let mark = Mark { position: Vec3::new(0.0, 0.0, 0.0), yaw: 1.0 };
            let mut walker = Walker::default();
            let mut on_the_way = std::collections::VecDeque::from(vec![Steer::default(); (late_ms / ms) as usize]);
            let mut walked = 0.0;
            for _ in 0..12_000 / ms {
                on_the_way.push_back(walker.steer(walk(), Some(mark), man.body(), ms));
                let before = man.feet;
                man.frame(on_the_way.pop_front().unwrap(), ms);
                walked += (man.feet - before).length();
            }
            let straight = Vec3::new(x, 0.0, z).length();
            let off = man.feet.length();
            assert!(off < 0.6 && man.speed == 0.0, "{ms} {x} {z}: {off} {}", man.speed);
            assert!(walked < straight + 1.0, "{ms} {x} {z}: walked {walked} of {straight}");
            assert!(man.up.abs() < 0.02, "{ms} {x} {z}: looks {} up", man.up);
        }
    }
}

#[test]
fn a_turn_does_not_go_past_and_takes_as_long_at_either_tick() {
    let gaze = Gaze::toward(0.4, 20.0);
    let took = |ms: u32| {
        let mut man = Man::new(0.0, 0.0, 0.0);
        let mut walker = Walker::default();
        let mut frames = 0;
        while heading_left(man.body().ahead, direction_of(gaze)).abs() > 0.03 {
            let steer = walker.steer(Aim::Look(gaze), None, man.body(), ms);
            assert!(!steer.forward && steer.yaw.abs() <= TURN_MOST * ms as f32 / 1000.0 + 1e-5);
            man.frame(steer, ms);
            frames += 1;
            assert!(frames < 1_000);
        }
        frames * ms
    };
    assert!(took(20).abs_diff(took(25)) <= 60, "{} {}", took(20), took(25));
}

#[test]
fn one_who_is_told_nothing_or_has_no_point_presses_nothing() {
    let man = Man::new(1.0, 1.0, 1.0);
    let mut walker = Walker::default();
    assert_eq!(walker.steer(Aim::Stay, None, man.body(), 25), Steer::default());
    assert_eq!(walker.steer(walk(), None, man.body(), 25), Steer::default());
}
