//! Vbrowser engine layer: the only crate that talks to Servo.
//!
//! Every other crate uses the types exported here instead of Servo's own, so a
//! Servo API change only touches this crate (ARQ-01).

mod api;
mod config;
mod controls;
mod cosmetic;
mod engine;
mod error;
mod favicon;
mod filter;
mod find;
mod force_dark;
mod input;
mod internal;
mod js;
mod page;
mod pages;
mod popups;
mod preferences;
mod rendering;
mod responses;
mod temporary;
mod types;
mod user_styles;
mod waker;

pub use api::{ApiCall, ApiMethod, ApiReply, InternalApi, NoApi};
pub use config::{EngineConfig, WebStorage};
pub use controls::{
    ControlAnswer, ControlChange, ControlId, ControlKind, DialogKind, FileRequest, MenuAction,
    MenuItem, PageControl, PageCursor, SelectEntry, SelectList, ViewportRect,
};
pub use cosmetic::{ElementHider, PageClasses};
pub use engine::Engine;
pub use error::EngineError;
pub use favicon::Favicon;
pub use filter::{AllowAll, FilterDecision, RequestFilter, ResourceKind, ResourceRequest};
pub use find::{FindMatches, FindRequest, FindTarget, MAX_MATCHES};
pub use input::{
    ButtonState, EngineInput, KeyInput, PointerButton, ScrollDelta, ViewportPoint, keyboard,
};
pub use internal::{INTERNAL_SCHEME, InternalPages, InternalResource};
pub use page::{EngineEvent, LoadState, PageId, PageState, SuspendedPage};
pub use popups::Opening;
pub use rendering::{PageCompositor, PageRect};
pub use types::{ScaleFactor, SearchEngine, SurfaceSize, WebAddress};
/// The address type used by [`ResourceRequest`] and [`ElementHider`].
pub use url::Url;
pub use waker::EngineWaker;
