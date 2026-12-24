use std::fmt;

use crate::check::Misuse;
use crate::condition::Mismatch;
use crate::files::Filing;
use crate::format::NoFormat;
use crate::kdl::Slip;
use crate::match_time::CutShort;
use crate::names::Naming;
use crate::reach::Unreached;
use crate::rules::Breach;
use crate::unfit::Unfit;

/// What is wrong in a file, and in which of its lines.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fault {
    /// Counted from 1.
    pub line: u32,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum What {
    Slip(Slip),
    NoFormat(NoFormat),
    Filing(Filing),
    Misuse(Misuse),
    Naming(Naming),
    Mismatch(Mismatch),
    Breach(Breach),
    Unfit(Unfit),
    Unreached(Unreached),
    CutShort(CutShort),
}

impl Fault {
    pub(crate) fn new(line: u32, what: impl Into<What>) -> Fault {
        Fault {
            line,
            what: what.into(),
        }
    }

    /// The message an author reads: `file:line: what is wrong`.
    pub fn in_file(&self, file: &str) -> String {
        format!("{file}:{}: {}", self.line, self.what)
    }
}

impl fmt::Display for What {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            What::Slip(slip) => slip.fmt(f),
            What::NoFormat(no_format) => no_format.fmt(f),
            What::Filing(filing) => filing.fmt(f),
            What::Misuse(misuse) => misuse.fmt(f),
            What::Naming(naming) => naming.fmt(f),
            What::Mismatch(mismatch) => mismatch.fmt(f),
            What::Breach(breach) => breach.fmt(f),
            What::Unfit(unfit) => unfit.fmt(f),
            What::Unreached(unreached) => unreached.fmt(f),
            What::CutShort(cut_short) => cut_short.fmt(f),
        }
    }
}

impl From<Slip> for What {
    fn from(slip: Slip) -> What {
        What::Slip(slip)
    }
}

impl From<NoFormat> for What {
    fn from(no_format: NoFormat) -> What {
        What::NoFormat(no_format)
    }
}

impl From<Filing> for What {
    fn from(filing: Filing) -> What {
        What::Filing(filing)
    }
}

impl From<Naming> for What {
    fn from(naming: Naming) -> What {
        What::Naming(naming)
    }
}

impl From<Mismatch> for What {
    fn from(mismatch: Mismatch) -> What {
        What::Mismatch(mismatch)
    }
}

impl From<Misuse> for What {
    fn from(misuse: Misuse) -> What {
        What::Misuse(misuse)
    }
}

impl From<Breach> for What {
    fn from(breach: Breach) -> What {
        What::Breach(breach)
    }
}

impl From<Unfit> for What {
    fn from(unfit: Unfit) -> What {
        What::Unfit(unfit)
    }
}

impl From<Unreached> for What {
    fn from(unreached: Unreached) -> What {
        What::Unreached(unreached)
    }
}

impl From<CutShort> for What {
    fn from(cut_short: CutShort) -> What {
        What::CutShort(cut_short)
    }
}
