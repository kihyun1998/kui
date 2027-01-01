//! What the undo and the redo of an input go back to.

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Moment {
    pub text: String,
    pub anchor: usize,
    pub caret: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    Typing,
    Deleting,
    Whole,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct History {
    undo: Vec<Moment>,
    redo: Vec<Moment>,
    joined_by: Option<Change>,
}

const MOST: usize = 100;

impl History {
    pub fn record(&mut self, change: Change, before: Moment) {
        let joins = match self.joined_by {
            Some(Change::Typing) => change == Change::Typing,
            Some(Change::Deleting) => change != Change::Whole,
            _ => false,
        };
        if !joins {
            if self.undo.len() == MOST {
                self.undo.remove(0);
            }
            self.undo.push(before);
        }
        self.joined_by = Some(change);
        self.redo.clear();
    }

    pub fn close(&mut self) {
        self.joined_by = None;
    }

    pub fn undo(&mut self, shown: &str, now: Moment) -> Option<Moment> {
        self.close();
        while let Some(before) = self.undo.pop() {
            if before.text != shown {
                self.redo.push(now);
                return Some(before);
            }
        }
        None
    }

    pub fn redo(&mut self, now: Moment) -> Option<Moment> {
        let after = self.redo.pop()?;
        self.undo.push(now);
        Some(after)
    }
}
