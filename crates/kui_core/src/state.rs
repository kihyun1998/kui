use std::{any::Any, cell::RefCell, collections::BTreeSet, marker::PhantomData, panic::Location, rc::Rc};

use crate::toast::Toasts;

pub(crate) type ScopeId = u64;

struct Slot {
    generation: u32,
    scope: ScopeId,
    alive: bool,
    value: Option<Box<dyn Any>>,
}

#[derive(Default)]
struct Store {
    slots: Vec<Slot>,
    free: Vec<u32>,
    dirty: BTreeSet<ScopeId>,
    waiting: Vec<(u32, Box<dyn FnOnce()>)>,
    wake: Option<Rc<dyn Fn()>>,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::default();
}

/// A handle to a value owned by one component. Copy it into as many closures as needed.
pub struct State<T> {
    index: u32,
    generation: u32,
    marker: PhantomData<fn() -> T>,
}

impl<T> Clone for State<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for State<T> {}

enum Taken {
    Value(Box<dyn Any>),
    InUse,
    Gone,
}

impl<T: 'static> State<T> {
    fn new(scope: ScopeId, value: T) -> Self {
        STORE.with_borrow_mut(|s| {
            let value: Option<Box<dyn Any>> = Some(Box::new(value));
            let index = s.free.pop().unwrap_or_else(|| {
                s.slots.push(Slot { generation: 0, scope, alive: false, value: None });
                (s.slots.len() - 1) as u32
            });
            let slot = &mut s.slots[index as usize];
            slot.scope = scope;
            slot.alive = true;
            slot.value = value;
            Self { index, generation: slot.generation, marker: PhantomData }
        })
    }

    /// Makes one outside a component, with what [`release`] takes to end it.
    #[track_caller]
    pub(crate) fn owned(scope: ScopeId, value: T) -> (Self, Cell) {
        let state = Self::new(scope, value);
        (state, Cell { site: Location::caller(), nth: 0, index: state.index, handle: Box::new(state) })
    }

    fn take(self) -> Taken {
        STORE.with_borrow_mut(|s| {
            let slot = &mut s.slots[self.index as usize];
            if !slot.alive || slot.generation != self.generation {
                return Taken::Gone;
            }
            slot.value.take().map_or(Taken::InUse, Taken::Value)
        })
    }

    fn put_back(self, value: Box<dyn Any>, changed: bool) {
        let (wake, waiting) = STORE.with_borrow_mut(|s| {
            let slot = &mut s.slots[self.index as usize];
            if !slot.alive || slot.generation != self.generation {
                return (None, Vec::new());
            }
            slot.value = Some(value);
            let scope = slot.scope;
            let (ready, rest) = std::mem::take(&mut s.waiting).into_iter().partition(|(i, _)| *i == self.index);
            s.waiting = rest;
            let first = changed && s.dirty.insert(scope);
            (if first { s.wake.clone() } else { None }, ready)
        });
        if let Some(wake) = wake {
            wake();
        }
        for (_, update) in waiting {
            update();
        }
    }

    /// Reads the value by reference.
    ///
    /// # Panics
    ///
    /// Panics when called inside this same state's [`update`](Self::update), or after its component was removed.
    #[track_caller]
    pub fn with<R>(self, read: impl FnOnce(&T) -> R) -> R {
        match self.take() {
            Taken::Value(value) => {
                let result = read(value.downcast_ref().expect("state type is fixed by its handle"));
                self.put_back(value, false);
                result
            }
            Taken::InUse => panic!("this state is being read or updated further up the call stack; use the value passed to that closure"),
            Taken::Gone => panic!("this state belongs to a component that is no longer on screen"),
        }
    }

    /// Returns a clone of the value. See [`with`](Self::with) for when it panics.
    #[track_caller]
    pub fn get(self) -> T
    where
        T: Clone,
    {
        self.with(T::clone)
    }

    /// Changes the value and runs its component again before the next frame.
    ///
    /// A nested update of the same state waits for the outer one. An update after the component was removed does nothing.
    pub fn update(self, change: impl FnOnce(&mut T) + 'static) {
        match self.take() {
            Taken::Value(mut value) => {
                change(value.downcast_mut().expect("state type is fixed by its handle"));
                self.put_back(value, true);
            }
            Taken::InUse => STORE.with_borrow_mut(|s| s.waiting.push((self.index, Box::new(move || self.update(change))))),
            Taken::Gone => {}
        }
    }

    /// Replaces the value. See [`update`](Self::update).
    pub fn set(self, value: T) {
        self.update(move |v| *v = value);
    }
}

pub(crate) struct Cell {
    site: &'static Location<'static>,
    nth: usize,
    index: u32,
    handle: Box<dyn Any>,
}

/// What a component function uses to reach its own state.
pub struct Cx {
    pub(crate) scope: ScopeId,
    pub(crate) cells: Vec<Cell>,
    pub(crate) seen: Vec<&'static Location<'static>>,
    pub(crate) toasts: Toasts,
}

impl Cx {
    /// Returns what shows short notices at the bottom of the window. A handler can keep it.
    pub fn toasts(&self) -> Toasts {
        self.toasts
    }

    /// Returns this component's state for this line of code, creating it the first time.
    ///
    /// The line identifies the state, so a call may sit inside an `if`. Calls repeated in a loop are told apart by their order.
    #[track_caller]
    pub fn state<T: 'static>(&mut self, init: impl FnOnce() -> T) -> State<T> {
        let site = Location::caller();
        let nth = self.seen.iter().filter(|s| **s == site).count();
        self.seen.push(site);
        let known = self.cells.iter().find(|c| c.site == site && c.nth == nth);
        if let Some(state) = known.and_then(|c| c.handle.downcast_ref::<State<T>>()) {
            return *state;
        }
        let state = State::new(self.scope, init());
        self.cells.push(Cell { site, nth, index: state.index, handle: Box::new(state) });
        state
    }
}

pub(crate) fn release(cells: impl IntoIterator<Item = Cell>) {
    let values: Vec<_> = STORE.with_borrow_mut(|s| {
        cells
            .into_iter()
            .map(|c| {
                let slot = &mut s.slots[c.index as usize];
                slot.alive = false;
                slot.generation += 1;
                s.free.push(c.index);
                slot.value.take()
            })
            .collect()
    });
    drop(values);
}

pub(crate) fn clear_dirty(scope: ScopeId) -> bool {
    STORE.with_borrow_mut(|s| s.dirty.remove(&scope))
}

pub(crate) fn dirty() -> Vec<ScopeId> {
    STORE.with_borrow(|s| s.dirty.iter().copied().collect())
}

/// Sets what runs when a state change needs a new frame.
pub fn on_wake(wake: impl Fn() + 'static) {
    STORE.with_borrow_mut(|s| s.wake = Some(Rc::new(wake)));
}
