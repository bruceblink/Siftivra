# Siftivra UI prototype based on LatestNews

This is an independent Vite and React prototype. It does not change the Rust or Rune application and it does not connect to a service.

## Reference points

- LatestNews `/feed` provides the main feed layout, scope switch, rounded surface panels, status pills, source and category summaries, and reading actions.
- LatestNews `/archive` provides the archive query form, UTC date filter, result state, event detail entry, and retry language.
- Siftivra adds a desktop workbench view with a persistent detail rail and explicit local reading state.

## Run

```sh
npm install
npm run dev
```

Use `npm run build` for a production build. The prototype uses synthetic article data and does not prove runtime integration with LatestNews.

## Implemented interactions

- Feed, History Archive, and Reading List navigation.
- Scope, source, category, time, and keyword filters.
- Article selection with detail rail.
- Read, saved, and hidden state changes.
- Refresh loading state and simulated error state.
- Empty results state.
- Light and dark theme toggle.
- Arrow key selection and responsive narrow layout.

This artifact is a product and interaction review prototype. It is not production UI code.
