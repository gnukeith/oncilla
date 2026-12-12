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

#[path = "../src/frame.rs"]
mod frame;

#[kani::proof]
fn raw_display_region() {
    let word = || usize::from(kani::any::<u16>());
    let (width, height) = (word(), word());
    let Some(screen) = frame::Size::new(width, height) else {
        assert!(width == 0 || height == 0 || width > 4096 || height > 2160);
        return;
    };
    assert_eq!(screen.bytes(), width * 4 * height);
    assert!(screen.bytes() > 0 && screen.bytes() <= 4096 * 2160 * 4);
    let rect = [word(), word(), word(), word()];
    let [x, y, w, h] = rect;
    let old = kani::any::<usize>();
    let mut budget = old;
    let region = screen.region(rect, &mut budget);
    assert_eq!(
        region.is_some(),
        w > 0 && h > 0 && x + w <= width && y + h <= height && w * h <= old
    );
    let Some(region) = region else {
        assert_eq!(budget, old);
        return;
    };
    assert_eq!(budget + w * h, old);
    assert_eq!(screen.stride, width * 4);
    assert_eq!(region.first, y);
    assert_eq!(region.rows, h);
    assert!(region.first + region.rows <= height);
    assert_eq!(region.bytes.start, x * 4);
    assert_eq!(region.bytes.end - region.bytes.start, w * 4);
    assert!(region.bytes.start < region.bytes.end);
    assert!(region.bytes.end <= screen.stride);
}
