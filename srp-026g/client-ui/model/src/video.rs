//! Video settings have three distinct values. The control displays an
//! uncommitted selection. Apply updates the saved value, and some rows
//! only take effect when the game reports the new running value.
#![forbid(unsafe_code)]

use crate::Name;
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Index(u32);

impl Index {
    pub fn number(self) -> u32 {
        self.0
    }

    fn parse(text: &str, count: u32) -> Option<Self> {
        if text.starts_with('+') || text.len() > 1 && text.starts_with('0') {
            return None;
        }
        let index: u32 = text.parse().ok()?;
        (index < count).then_some(Self(index))
    }
}

/// A missing running value is allowed only for a setting that goes
/// live on Apply. A withdrawn list is a separate event.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Running {
    Live,
    Reported(Index),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Report {
    saved: Index,
    running: Running,
    count: u32,
}

impl Report {
    pub fn parse(count: usize, saved: &str, running: Option<&str>) -> Option<Self> {
        let count = u32::try_from(count).ok()?;
        Some(Self {
            saved: Index::parse(saved, count)?,
            running: match running {
                Some(index) => Running::Reported(Index::parse(index, count)?),
                None => Running::Live,
            },
            count,
        })
    }

    fn selection(self, raw: i32) -> Option<Index> {
        let index = u32::try_from(raw).ok()?;
        (index < self.count).then_some(Index(index))
    }

    fn edit(self, raw: i32) -> Option<Index> {
        self.selection(raw).filter(|&v| v != self.saved)
    }
}

#[derive(Clone, Copy, Debug, Default)]
enum State {
    #[default]
    Waiting,
    AwaitingCaptions(Report),
    Installed(Report),
}

/// The widget owns the preview between replies. Capture it before
/// replacing its data provider. Never consult a half-rebuilt widget.
#[derive(Default)]
pub struct Row(Cell<State>);

impl Row {
    /// Switches in the effects panel share one pair of translated
    /// "off" and "on" captions that can arrive after their values.
    pub fn defer(&self, report: Report) {
        self.0.set(State::AwaitingCaptions(report));
    }

    pub fn report(&self) -> Option<Report> {
        match self.0.get() {
            State::Installed(report) | State::AwaitingCaptions(report) => Some(report),
            State::Waiting => None,
        }
    }

    fn installed(&self) -> Option<Report> {
        match self.0.get() {
            State::Installed(report) => Some(report),
            _ => None,
        }
    }

    pub fn answer(&self, report: Report, displayed: i32) -> Index {
        let previous = self.0.replace(State::Installed(report));
        if let State::Installed(old) = previous
            && old.saved == report.saved
            && old.edit(displayed).is_some()
            && let Some(edit) = report.selection(displayed)
        {
            return edit;
        }
        report.saved
    }

    pub fn withdraw(&self) {
        self.0.set(State::Waiting);
    }

    pub fn saved(&self) -> Option<Index> {
        self.installed().map(|r| r.saved)
    }

    pub fn pending(&self, displayed: i32) -> bool {
        self.installed().and_then(|r| r.edit(displayed)).is_some()
    }

    pub fn restart(&self) -> bool {
        self.installed()
            .is_some_and(|r| matches!(r.running, Running::Reported(active) if active != r.saved))
    }

    /// The caller can receive a new answer inside its write callback.
    /// No state from this write is published after that callback.
    pub fn apply(&self, displayed: i32) -> Option<Index> {
        let mut row = self.installed()?;
        row.saved = row.edit(displayed)?;
        self.0.set(State::Installed(row));
        Some(row.saved)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Vulkan {
    Overlay,
    TearFree,
    DedicatedGpu,
}

impl Vulkan {
    pub const ALL: [Self; 3] = [Self::Overlay, Self::TearFree, Self::DedicatedGpu];

    pub const fn name(self) -> Name {
        match self {
            Self::Overlay => "srp_dxvk_overlay",
            Self::TearFree => "srp_dxvk_tear_free",
            Self::DedicatedGpu => "srp_dxvk_dedicated_gpu",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|row| row.name() == name)
    }
}

#[derive(Default)]
pub struct Options([Row; Vulkan::ALL.len()]);

impl Options {
    pub fn row(&self, option: Vulkan) -> &Row {
        &self.0[option as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_complete_report_can_install_a_row() {
        for value in ["", "-1", "+0", "1.0", "00", "02", " 1", "3", "4294967296"] {
            assert!(Report::parse(3, value, None).is_none());
            assert!(Report::parse(3, "0", Some(value)).is_none());
        }
        assert!(Report::parse(0, "0", None).is_none());
        assert_eq!(Report::parse(12, "11", None).unwrap().saved, Index(11));
    }

    #[test]
    fn preserve_a_pick_only_while_it_still_applies() {
        let row = Row::default();
        let initial = Report::parse(3, "0", Some("0")).unwrap();
        assert_eq!(row.apply(1), None);
        assert_eq!(row.answer(initial, 1), Index(0));
        assert_eq!(row.answer(initial, 2), Index(2));
        let shorter = Report::parse(2, "0", Some("0")).unwrap();
        assert_eq!(row.answer(shorter, 2), Index(0));
        assert_eq!(row.apply(-1), None);
        assert!(!row.pending(2));
        assert!(row.pending(1));
        assert_eq!(row.apply(1), Some(Index(1)));
        assert_eq!(row.apply(1), None);
        assert!(row.restart());
        let started = Report::parse(2, "1", Some("1")).unwrap();
        assert_eq!(row.answer(started, 0), Index(0));
        assert!(!row.restart());
        // A different saved value is authoritative.
        assert_eq!(row.answer(initial, 1), Index(0));
        assert_eq!(row.saved(), Some(Index(0)));
        row.withdraw();
        assert!(row.saved().is_none());
        assert!(!row.pending(1));
        assert!(!row.restart());
        assert_eq!(row.apply(1), None);
        assert_eq!(row.answer(started, 0), Index(1));
    }

    #[test]
    fn report_before_captions_cannot_send_a_default() {
        let row = Row::default();
        row.defer(Report::parse(2, "1", Some("0")).unwrap());
        assert_eq!(row.saved(), None);
        assert_eq!(row.apply(0), None);
        assert!(!row.pending(0));
        assert_eq!(row.answer(row.report().unwrap(), 0), Index(1));
        assert_eq!(row.saved(), Some(Index(1)));
        assert!(row.restart());
        row.withdraw();
        assert_eq!(row.report(), None);
    }

    #[test]
    fn live_options_do_not_need_a_restart() {
        let row = Row::default();
        row.answer(Report::parse(2, "1", None).unwrap(), 0);
        assert_eq!(row.apply(0), Some(Index(0)));
        assert!(!row.restart());
    }

    #[test]
    fn vulkan_panel_holds_only_its_three_rows() {
        let options = Options::default();
        let yes = Report::parse(2, "1", Some("0")).unwrap();
        options.row(Vulkan::Overlay).answer(yes, 0);
        assert_eq!(options.row(Vulkan::TearFree).saved(), None);
        for option in Vulkan::ALL {
            assert_eq!(Vulkan::named(option.name()), Some(option));
        }
        for name in ["srp_dxvk", "srp_dxvk_frame_limit", "srp_dxvk_low_latency"] {
            assert_eq!(Vulkan::named(name), None);
        }
    }
}
