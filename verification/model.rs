//! Kani checks the same Rust sources linked into the app, without its GUI dependencies.
#![forbid(unsafe_code)]
#![allow(dead_code)]
extern crate self as oncilla_gate;
#[path = "gate.rs"]
mod policy;
pub use policy::*;
#[path = "../src/authority.rs"]
mod authority;

use authority::{Permit, Review};

// All possible starting states and review inputs. These one-step obligations
// establish closure of Spent/Revoked for any number of serialized operations.
#[kani::proof]
fn permit_transition() {
    let mut state = match kani::any::<u8>() {
        0 => Permit::Pending,
        1 => Permit::Approved,
        2 => Permit::Spent,
        _ => Permit::Revoked,
    };
    let pending = state == Permit::Pending;
    let approved = state == Permit::Approved;
    let revoked = state == Permit::Revoked;
    let spent = state == Permit::Spent;
    match kani::any::<u8>() {
        0 => {
            let r = Review {
                primary: kani::any(),
                local: kani::any(),
                manual: kani::any(),
                same_request: kani::any(),
                same_panel: kani::any(),
                same_model: kani::any(),
                busy: kani::any(),
            };
            let allowed = pending
                && r.primary
                && r.local
                && !r.manual
                && !r.busy
                && r.same_request
                && r.same_model
                && r.same_panel;
            assert_eq!(state.approve(r), allowed);
            assert_eq!(state == Permit::Approved, approved || allowed);
            assert_eq!(state == Permit::Pending, pending && !allowed);
        }
        1 => {
            assert_eq!(state.claim(), approved);
            assert_eq!(state == Permit::Spent, spent || approved);
            assert_eq!(state == Permit::Pending, pending);
            assert!(!state.claim());
        }
        _ => {
            state.revoke();
            assert!(state == Permit::Revoked);
            assert!(!state.claim());
        }
    }
    if revoked {
        assert!(state == Permit::Revoked);
    }
    if spent {
        assert!(matches!(state, Permit::Spent | Permit::Revoked));
    }
}

#[kani::proof]
fn new_permit_has_no_authority() {
    let mut state = Permit::default();
    assert!(state == Permit::Pending);
    assert!(!state.claim());
}
