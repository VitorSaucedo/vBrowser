//! Vbrowser tab model: the order of tabs, which one is active, and which idle
//! tabs to suspend to save memory.
//!
//! The model is engine-agnostic: tabs are identified by small `Copy` keys, so
//! every rule here is testable without Servo.

mod closed;
mod id;
mod strip;
mod suspension;

pub use closed::{ClosedTab, ClosedTabs};
pub use id::{TabId, TabIds};
pub use strip::TabStrip;
pub use suspension::{Activity, SuspensionPolicy};
