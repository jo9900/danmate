//! Features that rely on Bilibili's non-public web interfaces.
//!
//! Everything in here is gated behind the `unofficial` cargo feature so that
//! public builds can leave it out entirely.

pub mod login;
