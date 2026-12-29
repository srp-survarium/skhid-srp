//! The match's tasks at the top right, one under the other: each with its
//! icon, how far it is and a bar of that. With Tab, what each asks for
//! stands left of it. They are the quests the player took in the lobby.
#![forbid(unsafe_code)]
use super::frame::{Frame, Slot};
use super::read::{Row, exactly, flag, list, number, text, uint};
use crate::Value;
use crate::ui::{Clip, Item, Label, Scene, Symbol};
use std::fmt;
use ui_model::{Fault, Reply};

/// A number as far as it is shown: whole tenths.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Tenths(u32);

impl Tenths {
    fn parse(value: &Value) -> Reply<Self> {
        let n = number(value)?;
        if n < 0. {
            return Err(Fault::Argument);
        }
        // Cut, not rounded, but for the hair a single is off: 1.1 is 1.1.
        Ok(Self(((n + 0.005) / 0.1) as u32))
    }
}

impl fmt::Display for Tenths {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.0 / 10, self.0 % 10) {
            (whole, 0) => write!(f, "{whole}"),
            (whole, tenth) => write!(f, "{whole}.{tenth}"),
        }
    }
}

/// How far a task is. A finished one has no look of its own: its bar is
/// full.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Progress {
    /// So many of so many: a section of the bar each.
    Count { done: u32, of: u32 },
    /// Kills a death, against a ratio above 0.
    Ratio { done: Tenths, of: Tenths },
    /// Shots that hit, in per cent.
    Accuracy { done: Tenths, of: Tenths },
}

impl Progress {
    /// The game does not say which of its two shares it is. A ratio asked
    /// for is 2.5 at most, an accuracy 15 at least.
    const LEAST_ACCURACY: Tenths = Tenths(100);

    fn share(done: Tenths, of: Tenths) -> Reply<Self> {
        match of.0 {
            0 => Err(Fault::Argument),
            n if n < Self::LEAST_ACCURACY.0 => Ok(Self::Ratio { done, of }),
            _ => Ok(Self::Accuracy { done, of }),
        }
    }

    fn text(self) -> String {
        match self {
            Self::Count { done, .. } => done.to_string(),
            Self::Ratio { done, .. } => done.to_string(),
            Self::Accuracy { done, .. } => format!("{done}%"),
        }
    }

    /// What is lit of a bar this long: where each piece begins and its
    /// length.
    fn lit(self, bar: f64) -> Vec<(f64, f64)> {
        const GAP: f64 = 1.;
        match self {
            Self::Count { done, of } => {
                let sections = f64::from(of);
                let section = (bar - (sections - 1.) * GAP) / sections;
                (0..done.min(of))
                    .map(|at| (f64::from(at) * (section + GAP), section))
                    .collect()
            }
            Self::Ratio { done, of } | Self::Accuracy { done, of } => {
                vec![(0., bar * f64::from(done.0.min(of.0)) / f64::from(of.0))]
            }
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Task {
    /// The art's frame of its icon.
    pub icon: u32,
    pub progress: Progress,
    /// What it asks for, in the player's language, with the number.
    pub goal: String,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Message {
    /// A setting, like the next.
    Show(bool),
    Alpha(f64),
    Tasks(Vec<Task>),
}

fn task(value: &Value) -> Reply<Task> {
    let row = Row::of(value)?;
    let (done, of) = (row.get("current_progress")?, row.get("required")?);
    let progress = if flag(row.get("is_ratio")?)? {
        Progress::share(Tenths::parse(done)?, Tenths::parse(of)?)?
    } else {
        Progress::Count {
            done: uint(done)?,
            of: uint(of)?,
        }
    };
    // The call has a list of them. Every quest of the game has one.
    let goals = list(row.get("tasks")?, |goal| text(Row::of(goal)?.get("text")?))?;
    let [goal] = goals.try_into().map_err(|_| Fault::Argument)?;
    Ok(Task {
        icon: uint(row.get("quest_icon")?)?,
        progress,
        goal,
    })
}

impl Message {
    /// The game's own table of them has so many places. A faction gives
    /// three at once.
    const MOST: usize = 4;

    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "show_quests_progress" => {
                let [shown] = exactly(args)?;
                flag(shown).map(Self::Show)
            }
            "set_quests_alpha" => {
                let [alpha] = exactly(args)?;
                number(alpha).map(Self::Alpha)
            }
            "set_quests_progress" => {
                let [tasks] = exactly(args)?;
                let tasks = list(tasks, task)?;
                if tasks.len() > Self::MOST {
                    return Err(Fault::Argument);
                }
                Ok(Self::Tasks(tasks))
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}

struct Art {
    task: Symbol,
    section: Symbol,
    goal: Symbol,
}

fn part(scene: &Scene<'_>, parent: Clip, name: &str) -> Reply<Clip> {
    scene.clip(parent, name).ok_or(Fault::Artwork)
}

fn field(scene: &Scene<'_>, parent: Clip) -> Reply<Label> {
    scene.label(parent, "textField").ok_or(Fault::Artwork)
}

impl Art {
    fn new(scene: &Scene<'_>) -> Reply<Self> {
        Ok(Self {
            task: scene.symbol("SrvQustListRenderer")?,
            section: scene.symbol("SectionRenderer")?,
            goal: scene.symbol("TaskRenderer")?,
        })
    }

    fn task(&self, scene: &Scene<'_>, list: Item, task: &Task) -> Reply<Clip> {
        let row = scene.spawn(list, self.task, "task")?;
        scene.stop(row)?;
        scene.stop_at(part(scene, row, "questIcon")?, task.icon as usize)?;
        let number = field(scene, row)?;
        scene.keep_look(number)?;
        scene.set_text(number, &task.progress.text())?;
        let bar = part(scene, row, "sectionIndicator")?;
        // Not to be seen: the place and the length of the bar.
        let track = part(scene, bar, "track")?;
        scene.stop(track)?;
        let (left, _) = scene.position(track)?;
        for (from, length) in task.progress.lit(scene.size(track).0.trunc()) {
            let piece = scene.spawn(bar.into(), self.section, "lit")?;
            // Its other frame is a section that is not lit: empty.
            scene.stop_at(piece, 0)?;
            scene.set_width(piece, length)?;
            scene.place_x(piece, left + from)?;
        }
        Ok(row)
    }

    fn goal(&self, scene: &Scene<'_>, list: Item, goal: &str) -> Reply<Clip> {
        let row = scene.spawn(list, self.goal, "goal")?;
        let words = field(scene, row)?;
        scene.fit_from_left(words)?;
        scene.set_text(words, goal)?;
        let (_, height) = scene.text_size(words)?;
        scene.place_y(words, (86. - height) / 2. - 5.)?;
        scene.set_height(part(scene, row, "selectSprite")?, height)?;
        Ok(row)
    }
}

/// One of the two lists. The movie's stretched their ground to the rows and
/// the rows back, by sizes in whole twentieths of a unit, and a ten
/// thousandth was left over: a shade at some edges. Both steps are here for
/// the comparison with the panels and go with them.
struct List {
    ground: Item,
    rows: Item,
    /// The ground's scale across and the rows' in it.
    across: (f64, f64),
}

impl List {
    // The ground is 399 x 55 in the art. The scales are the art's own, in
    // its file's 65536ths, or that of the 62 units a task has.
    const TASKS: (f64, f64) = (62. / 399., 285. * 65_536. / 46_811. / 62.);
    const GOALS: (f64, f64) = (57_979. / 65_536., 65_536. / 57_979.);

    fn new(scene: &Scene<'_>, slot: Item, across: (f64, f64)) -> Reply<Self> {
        let ground = scene.group(slot, "list")?;
        Ok(Self {
            ground,
            rows: scene.group(ground, "rows")?,
            across,
        })
    }

    fn fit(&self, scene: &Scene<'_>, height: f64) -> Reply<()> {
        scene.stretch(self.ground, (self.across.0, height / 55.))?;
        let back = 85. * 65_536. / 101_271. / height;
        scene.stretch(self.rows, (self.across.1, back))
    }
}

/// A task as drawn, in its two places.
struct Drawn {
    task: Clip,
    goal: Clip,
}

pub(super) struct Tasks {
    art: Art,
    list: List,
    /// What the tasks ask for. The frame shows its slot with Tab.
    goals: List,
    /// From the top. They stay from match to match until the game tells
    /// others.
    rows: Vec<Drawn>,
}

impl Tasks {
    const ROW: f64 = 85.;
    /// The list ends so far under its last row.
    const END: f64 = 10.;
    /// Free under it, before the part below.
    const BELOW: f64 = 20.;

    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        let mut tasks = Self {
            art: Art::new(scene)?,
            list: List::new(scene, frame.slot(Slot::Tasks), List::TASKS)?,
            goals: List::new(scene, frame.slot(Slot::TaskTexts), List::GOALS)?,
            rows: Vec::new(),
        };
        // One is drawn once now, so that what its art lacks is found here
        // and not in a match.
        let sample = Task {
            icon: 0,
            progress: Progress::Count { done: 1, of: 1 },
            goal: String::new(),
        };
        tasks.write(scene, &[sample])?;
        tasks.write(scene, &[])?;
        tasks.show(scene, false)?;
        Ok(tasks)
    }

    pub fn handle(&mut self, scene: &Scene<'_>, message: &Message) -> Reply<()> {
        match message {
            Message::Show(shown) => self.show(scene, *shown),
            // What they ask for stays as clear as it is.
            Message::Alpha(alpha) => scene.fade(self.list.ground, *alpha),
            Message::Tasks(tasks) => self.write(scene, tasks),
        }
    }

    fn show(&self, scene: &Scene<'_>, shown: bool) -> Reply<()> {
        scene.show(self.list.ground, shown)?;
        scene.show(self.goals.ground, shown)
    }

    fn write(&mut self, scene: &Scene<'_>, tasks: &[Task]) -> Reply<()> {
        for Drawn { task, goal } in self.rows.drain(..) {
            scene.remove(task)?;
            scene.remove(goal)?;
        }
        for (at, task) in tasks.iter().enumerate() {
            let row = Drawn {
                task: self.art.task(scene, self.list.rows, task)?,
                goal: self.art.goal(scene, self.goals.rows, &task.goal)?,
            };
            let y = at as f64 * Self::ROW;
            scene.place_y(row.task, y)?;
            scene.place_y(row.goal, y)?;
            self.rows.push(row);
        }
        self.list.fit(scene, self.height())?;
        self.goals.fit(scene, self.height())
    }

    fn height(&self) -> f64 {
        self.rows.len() as f64 * Self::ROW + Self::END
    }

    /// Where the part under them begins, from the top of the screen, also
    /// when they do not show.
    pub fn below(&self, scene: &Scene<'_>, frame: &Frame) -> Reply<f64> {
        let (_, top) = scene.position(frame.slot(Slot::Tasks))?;
        Ok(top + self.height() + Self::BELOW)
    }
}

#[cfg(test)]
mod tests {
    use super::super::read::testing::{refused, row, with};
    use super::*;

    fn told(done: f64, of: f64, share: bool) -> Value {
        row(&[
            ("faction_id", 1u32.into()),
            ("quest_icon", 8u32.into()),
            ("current_progress", Value::Number(done)),
            ("required", Value::Number(of)),
            ("is_ratio", share.into()),
            ("tasks", vec![row(&[("text", "Win".into())])].into()),
        ])
    }

    fn progress(done: f64, of: f64, share: bool) -> Progress {
        task(&told(done, of, share)).unwrap().progress
    }

    /// The game's numbers are singles.
    fn single(n: f32) -> f64 {
        n.into()
    }

    #[test]
    fn a_task_is_a_count_a_ratio_or_an_accuracy() {
        let count = progress(2., 6., false);
        assert_eq!(count, Progress::Count { done: 2, of: 6 });
        let ratio = progress(single(5. / 3.), single(1.1), true);
        let (done, of) = (Tenths(16), Tenths(11));
        assert_eq!(ratio, Progress::Ratio { done, of });
        let accuracy = progress(single(700. / 21.), single(0.15) * 100., true);
        let (done, of) = (Tenths(333), Tenths(150));
        assert_eq!(accuracy, Progress::Accuracy { done, of });
        assert_eq!(
            [count, ratio, accuracy].map(Progress::text),
            ["2", "1.6", "33.3%"]
        );
        // A whole number has no tenth.
        assert_eq!(progress(3., single(2.5), true).text(), "3");
        assert_eq!(progress(0., 45., true).text(), "0%");
    }

    #[test]
    fn a_count_lights_its_sections_and_a_share_a_length() {
        let lit = |done, of, share| progress(done, of, share).lit(43.);
        assert_eq!(lit(0., 4., false), []);
        assert_eq!(lit(2., 4., false), [(0., 10.), (11., 10.)]);
        assert_eq!(lit(1., 1., false), [(0., 43.)]);
        // Never past the end.
        assert_eq!(lit(5., 4., false), lit(4., 4., false));
        assert_eq!(lit(1., 2., true), [(0., 21.5)]);
        assert_eq!(lit(0., 2., true), [(0., 0.)]);
        assert_eq!(lit(90., 45., true), [(0., 43.)]);
    }

    #[test]
    fn what_the_game_never_tells_of_a_task_is_refused() {
        let good = told(2., 6., false);
        let goal = |text: &str| row(&[("text", text.into())]);
        let mut calls: Vec<Vec<Value>> = [
            told(0.5, 6., false),
            told(-1., 6., false),
            told(-0.5, 2., true),
            told(1., 0., true),
            with(&good, "tasks", Some(Value::List(vec![]))),
            with(&good, "tasks", Some(vec![goal("a"), goal("b")].into())),
        ]
        .into_iter()
        .map(|task| vec![Value::List(vec![task])])
        .collect();
        calls.push(vec![Value::List(vec![good.clone(); 5])]);
        refused(Message::parse, "set_quests_progress", &calls);
        let four = [Value::List(vec![good; 4])];
        assert!(Message::parse("set_quests_progress", &four).is_ok());
        let none = Message::parse("set_quests_progress", &[Value::List(vec![])]);
        assert_eq!(none, Ok(Message::Tasks(vec![])));
    }
}
