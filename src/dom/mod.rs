//! A small layer over egui that lays out screens like the App's React components do.
//!
//! A screen is a function from the state to a tree of [`El`]. Classes use the Tailwind names of the App
//! ([`style`]), `taffy` computes flexbox, grid and absolute positions, and [`run`] draws the tree with egui
//! and reports what was clicked. Nothing here is a browser: there is no HTML, CSS file or script.

mod el;
mod run;
pub mod style;
mod text;

pub use el::{Act, Anchor, El, Event, InputSpec, Run, div, icon, image, input, rich, select, textarea, txt};
pub use run::{Dom, Inputs};
pub use text::{set_base_size, set_metrics};
