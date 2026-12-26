//! The platform-free part of kui: views, state, layout, animation and text.

mod scene;
mod spring;
mod state;
mod text;
mod ui;
mod view;

pub use scene::{ATLAS_SIZE, Backend, Color, DirtyRows, Frame, Quad, Rect};
pub use state::{Cx, State, on_wake};
pub use ui::{NodeId, Role, Semantics, Ui};
pub use view::{Align, Button, Children, Element, Flex, Text, View, button, column, component, keyed, row, text};
