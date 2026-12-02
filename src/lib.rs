//! Reusable terminal card-game framework: cards, piles, the vim-style
//! app loop, actions, a timer, and rendering. No game knows anything
//! about rules, dealing, or turn order here -- that's up to the game
//! built on top (see `src/main.rs` for an example).

pub mod actions;
pub mod app;
pub mod cards;
pub mod command;
pub mod pile;
pub mod timer;
pub mod ui;
