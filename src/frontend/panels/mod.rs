//! Secondary panels for M5:
//! - Resizable Right Panel (`Details`, `Usage`, `Changes`) (`right_panel.rs`)
//! - Resizable Bottom Terminal Drawer (`terminal.rs`, Increment 5.3)

pub(crate) mod right_panel;

pub(crate) use right_panel::{RightPanelState, clamp_right_panel_width, right_panel};
