//! Features that rely on Bilibili's non-public web interfaces.
//!
//! Everything in here is gated behind the `unofficial` cargo feature so that
//! public builds can leave it out entirely.

pub mod api;
pub mod app_sign;
pub mod cover;
pub mod danmaku;
pub mod login;
pub mod messages;
pub mod packet;
pub mod room;
pub mod wbi;
