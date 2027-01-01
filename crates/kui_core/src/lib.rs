//! The platform-free part of kui: views, state, layout, animation and text.

mod brush;
mod clicks;
mod clipboard;
mod control;
mod edit;
mod edit_menu;
mod history;
mod motion;
mod overlay;
mod scene;
mod scroll;
mod spring;
mod state;
mod text;
mod theme;
mod tick;
mod toast;
mod tooltip;
mod ui;
mod view;

pub use clicks::DoubleClick;
pub use clipboard::Clipboard;
pub use edit::{Boundary, Edit};
pub use edit_menu::EditWords;
pub use overlay::{Dialog, Menu, MenuItem, dialog, item, menu};
pub use scene::{ATLAS_SIZE, Backend, Color, DirtyRows, Frame, Quad, Rect};
pub use scroll::{ScrollState, ScrollStep};
pub use state::{Cx, State, on_wake};
pub use theme::{Paint, Radius, Theme, Token};
pub use toast::{Toast, Toasts, toast};
pub use ui::{Character, Cursor, Editing, InputText, Key, NodeId, Role, Semantics, Ui};
pub use view::{
    Align, Button, Children, Component, Element, Flex, Input, Layer, List, Motion, Scroll, Tab, Tabs, Text, Toggle, View, Weight, button, card, checkbox, column, component, input,
    keyed, layer, list, row, scroll, switch, tab, tabs, text, themed,
};
