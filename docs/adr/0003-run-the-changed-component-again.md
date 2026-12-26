# Run the changed component again, and animate outside it

When state changes, kui runs that component's function again and compares the result with what is on screen, as Flutter and React do. Signals would update less, but every changing value would have to be wrapped in a closure, and forgetting one leaves the screen out of date without an error. Components will also be handed out as source for people and AI tools to edit, so plain code matters more than the saved work. The two were not measured against each other.

Animations never run a component. Hover and press springs live in the retained tree and move there on each frame, so smoothness does not depend on how much a component does.

## Consequences

- Views are plain Rust functions. There is no macro and no UI language.
- State is found by the line of code that asks for it, so it can sit inside an `if`. State made in a loop is told apart by order; use `keyed` when the order can change.
- Reading a state inside its own `update` panics. A nested `update` of the same state waits instead.
