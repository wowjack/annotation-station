//! Which of several coders' registers counts (FORMATS §5.3): the one with the highest stamp, and
//! among equal stamps the one of the coder with the highest id.

use super::Decision;
use crate::ids::CoderId;
use crate::model::Reg;

/// The register that counts: its stamp, author and value.
#[derive(Debug)]
pub(crate) struct Win<'a, T> {
    pub t: u64,
    pub by: &'a CoderId,
    pub v: &'a T,
}

impl<T> Win<'_, T> {
    pub fn decided(&self) -> Decision {
        Decision {
            t: self.t,
            by: self.by.clone(),
        }
    }

    pub fn won(&self) -> Won<T>
    where
        T: Clone,
    {
        Won {
            t: self.t,
            by: self.by.clone(),
            v: self.v.clone(),
        }
    }
}

/// The same, on its own: what somebody decided for everybody, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Won<T> {
    pub t: u64,
    pub by: CoderId,
    pub v: T,
}

impl<T> Won<T> {
    pub fn decided(&self) -> Decision {
        Decision {
            t: self.t,
            by: self.by.clone(),
        }
    }
}

/// One coder's registers, without what they wrote after `until`.
pub(crate) struct Offer<'a> {
    coder: &'a CoderId,
    until: u64,
}

impl<'a> Offer<'a> {
    pub fn of(coder: &'a CoderId) -> Self {
        Self::until(coder, u64::MAX)
    }

    pub fn until(coder: &'a CoderId, until: u64) -> Self {
        Self { coder, until }
    }

    /// Keeps the register with the highest `(t, coder id)`. Documents have distinct coders, so
    /// the value never has to break a tie.
    pub fn to<T>(&self, slot: &mut Option<Win<'a, T>>, reg: Option<&'a Reg<T>>) {
        if let Some(r) = reg.filter(|r| r.t <= self.until)
            && slot
                .as_ref()
                .is_none_or(|w| (r.t, self.coder) > (w.t, w.by))
        {
            *slot = Some(Win {
                t: r.t,
                by: self.coder,
                v: &r.v,
            });
        }
    }
}
