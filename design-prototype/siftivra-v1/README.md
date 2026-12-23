# Siftivra U1.1 UI prototype

This is an independent Vite and React prototype for the Siftivra UI reconstruction plan. It uses synthetic local data only. It does not import Rust code, call a crawler, or connect to LatestNews.

## Visual direction

The layout is informed by the attached Siftivra reference image and the existing LatestNews reference flows:

- A dark desktop shell with a compact title bar, persistent workspace navigation, and a three-zone Feed workspace.
- A blue selected row and low-contrast surfaces with thin separators. The selected row is the one strong accent in the reading flow.
- A right-side article inspector keeps source, status, identifier, and explicit open/save/read actions visible.
- `Remote opt-in` is a visible local state. Enabling it changes the prototype label only and never starts a request.

The prototype adds its own Siftivra visual language instead of copying LatestNews code or branding: a blue state accent, neutral graphite surfaces, small uppercase section labels, and a quiet information rail.

## Interactions

- Feed, History archive, Reading list, and Hidden workspaces.
- Search, source/category filters, clear, simulated loading and error states, and a valid empty state.
- Article selection, save/read/hide actions, detail actions, and explicit remote opt-in.
- `↑` / `↓` selects a row, `Enter` reports the explicit open action, and `Escape` clears selection or leaves an input.
- Light/dark theme toggle and responsive layouts for desktop, tablet, and narrow windows.

## Commands

```sh
npm install
npm run build
npm run test:sites
```

The output is a review artifact. It does not prove Rune native rendering or real browser service integration.
