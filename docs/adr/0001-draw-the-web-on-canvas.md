# Draw the web on canvas, with a hidden DOM

kui draws every platform with one 2D renderer of its own, so on the web it draws to a WebGL2 canvas instead of emitting DOM elements. Transparent DOM elements in the same font sit over the canvas and handle text input, selection, copying, scrolling and accessibility. DOM output would load faster and be indexed by search engines, but every component would then have to look and move the same in two rendering systems.

The choice was tested first with a throwaway prototype on the branch `prototype/web-canvas` (commit 61f5393). Its README holds the measurements.

## Considered Options

- **DOM only on the web:** the best first load, search indexing and native input. Rejected because it needs a second output for every component.
- **Both outputs:** Flutter removed its HTML renderer, citing maintenance cost, lower fidelity and split focus ([flutter/flutter#145954](https://github.com/flutter/flutter/issues/145954)).

## Consequences

- kui on the web is for apps. Search indexing stays weak, so kui's own site is plain HTML.
- Before a first release, Korean input must be checked with real keyboards on Windows Chrome, iOS Safari and Android Chrome, and the hidden DOM with a real screen reader. None of these has been checked.
- In-page find only reaches text that is currently rendered.
