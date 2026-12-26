//! The platform-free part of kui: views, state, layout, animation and text.

mod edit;
mod scene;
mod spring;
mod state;
mod text;
mod theme;
mod ui;
mod view;

pub use edit::{Boundary, Edit};
pub use scene::{ATLAS_SIZE, Backend, Color, DirtyRows, Frame, Quad, Rect};
pub use state::{Cx, State, on_wake};
pub use theme::{Paint, Radius, Theme, Token};
pub use ui::{Cursor, Editing, NodeId, Role, Semantics, Ui};
pub use view::{Align, Button, Children, Component, Element, Flex, Input, Text, View, button, column, component, input, keyed, row, text, themed};
