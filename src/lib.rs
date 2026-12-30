//! Control utility for the Glorious Model D Wireless mouse.
//!
//! - [`device`] talks to the mouse, or to a pretend one.
//! - [`features`] and [`profiles`] hold the settings and turn them into commands.
//! - [`config`] and [`notifications`] are the application's own files and alerts.

pub mod config;
pub mod device;
pub mod features;
pub mod notifications;
pub mod profiles;
