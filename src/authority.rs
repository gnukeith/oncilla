//! One instance per proposal. Only the UI can supply the review decision.
//! The worker must claim this permit atomically before committing an action.
#[derive(Default, PartialEq, Eq, Debug)]
pub enum Permit {
    #[default]
    Pending,
    Approved,
    Spent,
    Revoked,
}

pub struct Review {
    pub primary: bool,
    pub local: bool,
    pub manual: bool,
    pub same_request: bool,
    pub same_panel: bool,
    pub same_model: bool,
    pub busy: bool,
}

impl Permit {
    pub fn approve(&mut self, review: Review) -> bool {
        let matches = oncilla_gate::may_approve(
            review.same_request,
            review.same_panel,
            review.same_model,
            review.busy,
        );
        if *self != Self::Pending
            || !oncilla_gate::may_dispatch(review.primary, matches, review.local, review.manual)
        {
            return false;
        }
        *self = Self::Approved;
        true
    }

    pub fn claim(&mut self) -> bool {
        if *self != Self::Approved {
            return false;
        }
        *self = Self::Spent;
        true
    }

    pub fn revoke(&mut self) {
        *self = Self::Revoked;
    }
}
