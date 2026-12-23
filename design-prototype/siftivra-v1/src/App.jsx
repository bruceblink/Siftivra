import { useEffect, useMemo, useState } from "react";
import "./styles.css";

const ARTICLES = [
  { id: "rust-offline", title: "How Rust makes offline apps reliable", source: "Rust Blog", category: "Engineering", age: "12 min ago", summary: "A compact look at bounded workers, durable state, and recovery paths for local-first software.", url: "https://blog.rust-lang.org/" },
  { id: "cargo-lockfiles", title: "Cargo lockfiles keep fixture tests deterministic", source: "Hacker News", category: "Engineering", age: "28 min ago", summary: "Why reproducible inputs and explicit dependency identities make UI and crawler checks easier to trust.", url: "https://news.ycombinator.com/" },
  { id: "traits-filters", title: "Traits make filters composable", source: "Rust Blog", category: "Engineering", age: "41 min ago", summary: "A practical pattern for composing source, time, and status predicates without losing clear ownership.", url: "https://blog.rust-lang.org/" },
  { id: "small-gui", title: "A small GUI for offline reading", source: "Hacker News", category: "Product", age: "1 hr ago", summary: "The useful parts of a reader can stay focused: a stable list, an honest detail pane, and visible state.", url: "https://news.ycombinator.com/" },
  { id: "source-contracts", title: "Source contracts should fail closed", source: "Siftivra Notes", category: "Product", age: "2 hrs ago", summary: "Keep remote access explicit and validate incoming data before it reaches the reading workspace.", url: "https://example.test/siftivra/source-contracts" },
  { id: "archive-query", title: "Archive queries need a visible time boundary", source: "Siftivra Notes", category: "Research", age: "Yesterday", summary: "An archive form is easier to understand when its time range, result count, and failure state stay together.", url: "https://example.test/siftivra/archive" },
  { id: "feed-rows", title: "Designing feed rows that stay readable", source: "Design Notes", category: "Design", age: "Yesterday", summary: "Title hierarchy, source metadata, and three reading actions can fit without turning every row into a card.", url: "https://example.test/siftivra/feed-rows" },
  { id: "recovery", title: "Recovery is part of the reading experience", source: "Design Notes", category: "Product", age: "2 days ago", summary: "A stale list with a clear retry action is more useful than a blank screen after a recoverable failure.", url: "https://example.test/siftivra/recovery" },
];

const NAV = [
  ["feed", "◈", "Feed", "Unified discovery"],
  ["history", "⌕", "History archive", "Search past events"],
  ["reading", "▣", "Reading list", "Saved and read"],
  ["hidden", "×", "Hidden", "Muted items"],
];
const SCOPES = ["Unified feed", "Following", "Latest"];

function initialStates() {
  return { read: new Set(["small-gui"]), saved: new Set(["traits-filters"]), hidden: new Set() };
}

export function App() {
  const [workspace, setWorkspace] = useState("feed");
  const [theme, setTheme] = useState("dark");
  const [query, setQuery] = useState("");
  const [source, setSource] = useState("all");
  const [category, setCategory] = useState("all");
  const [scope, setScope] = useState(SCOPES[0]);
  const [status, setStatus] = useState("ready");
  const [remoteOptIn, setRemoteOptIn] = useState(false);
  const [selectedId, setSelectedId] = useState(ARTICLES[0].id);
  const [states, setStates] = useState(initialStates);

  const sources = useMemo(() => [...new Set(ARTICLES.map((article) => article.source))], []);
  const categories = useMemo(() => [...new Set(ARTICLES.map((article) => article.category))], []);
  const visible = useMemo(() => {
    const lower = query.trim().toLowerCase();
    return ARTICLES.filter((article) => {
      if (states.hidden.has(article.id) && workspace !== "hidden") return false;
      if (workspace === "reading" && !states.saved.has(article.id) && !states.read.has(article.id)) return false;
      if (workspace === "hidden" && !states.hidden.has(article.id)) return false;
      if (workspace === "history" && article.id === "feed-rows") return false;
      if (source !== "all" && article.source !== source) return false;
      if (category !== "all" && article.category !== category) return false;
      return !lower || `${article.title} ${article.source} ${article.category}`.toLowerCase().includes(lower);
    });
  }, [category, query, source, states, workspace]);
  const selected = visible.find((article) => article.id === selectedId) || null;

  useEffect(() => {
    if (selectedId && !selected && visible.length) setSelectedId(visible[0].id);
  }, [selected, selectedId, visible]);

  useEffect(() => {
    function handleKeyDown(event) {
      if (["INPUT", "SELECT", "TEXTAREA"].includes(event.target.tagName)) {
        if (event.key === "Escape") event.target.blur();
        return;
      }
      if (event.key === "Escape") {
        setSelectedId("");
        return;
      }
      if (!["ArrowDown", "ArrowUp", "Enter"].includes(event.key) || !visible.length) return;
      const index = visible.findIndex((article) => article.id === selectedId);
      if (event.key === "Enter" && selected) {
        event.preventDefault();
        setStatus(`Ready to open “${selected.title}” in the external browser.`);
        return;
      }
      event.preventDefault();
      const next = event.key === "ArrowDown"
        ? Math.min(index < 0 ? 0 : index + 1, visible.length - 1)
        : Math.max(index < 0 ? visible.length - 1 : index - 1, 0);
      setSelectedId(visible[next].id);
    }
    document.addEventListener("keydown", handleKeyDown);
    return () => document.removeEventListener("keydown", handleKeyDown);
  }, [selected, selectedId, visible]);

  function updateSet(name, id) {
    setStates((current) => {
      const next = new Set(current[name]);
      next.has(id) ? next.delete(id) : next.add(id);
      return { ...current, [name]: next };
    });
  }
  function refresh() {
    setStatus("loading");
    window.setTimeout(() => setStatus("ready"), 500);
  }
  function clearFilters() {
    setQuery("");
    setSource("all");
    setCategory("all");
  }

  return <div className={`prototype-window ${theme}`}>
    <div className="window-chrome" aria-hidden="true"><div className="traffic-lights"><i className="close" /><i className="minimize" /><i className="maximize" /></div><span>Siftivra / LatestNews reference</span><b /></div>
    <div className="app-shell">
      <Sidebar workspace={workspace} setWorkspace={setWorkspace} status={status} remoteOptIn={remoteOptIn} />
      <main className="main-column">
      <div className="mobile-nav" aria-label="Workspace navigation">
        {NAV.map(([id, icon, label]) => <button key={id} className={workspace === id ? "active" : ""} onClick={() => setWorkspace(id)}><span>{icon}</span>{label}</button>)}
      </div>
      <header className="topbar">
        <label className="search-field"><span>⌕</span><input value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search title or source" aria-label="Search title or source" /></label>
        <div className="topbar-actions"><span className="crumb">Siftivra / {NAV.find(([id]) => id === workspace)?.[2]}</span><button className="icon-button" onClick={() => setTheme(theme === "dark" ? "light" : "dark")} aria-label="Toggle theme">{theme === "dark" ? "☀" : "☾"}</button></div>
      </header>
      <div className="workspace-grid">
        <section className="content-column">
          <Hero workspace={workspace} status={status} refresh={refresh} />
          <Toolbar workspace={workspace} scope={scope} setScope={setScope} source={source} setSource={setSource} category={category} setCategory={setCategory} sources={sources} categories={categories} clearFilters={clearFilters} remoteOptIn={remoteOptIn} setRemoteOptIn={setRemoteOptIn} status={status} setStatus={setStatus} />
          {status === "loading" && <div className="status-notice" role="status">Refreshing local fixture…</div>}
          {status === "error" && <div className="status-notice error" role="status">The local fixture could not be refreshed. Current rows remain available.</div>}
          {status !== "ready" && status !== "loading" && status !== "error" && <div className="status-notice" role="status">{status}</div>}
          <ArticleList articles={visible} selectedId={selectedId} setSelectedId={setSelectedId} states={states} updateSet={updateSet} />
        </section>
        <aside className="inspector-column">
          <Detail article={selected} states={states} updateSet={updateSet} setStatus={setStatus} />
          <ReadingState states={states} />
          <SourceDistribution articles={visible} />
        </aside>
      </div>
      </main>
    </div>
  </div>;
}

function Sidebar({ workspace, setWorkspace, status, remoteOptIn }) {
  return <aside className="sidebar">
    <div className="brand"><div className="brand-mark">S</div><div><strong>Siftivra</strong><span>Discover what matters</span></div></div>
    <div className="sidebar-label">Workspace</div>
    <nav className="sidebar-nav" aria-label="Workspace navigation">
      {NAV.map(([id, icon, label, sublabel]) => <button key={id} className={workspace === id ? "active" : ""} onClick={() => setWorkspace(id)}><span className="nav-icon">{icon}</span><span><b>{label}</b><small>{sublabel}</small></span></button>)}
    </nav>
    <div className="remote-card"><div className="card-heading"><span>Remote opt-in</span><span className={`dot ${remoteOptIn ? "on" : ""}`} /></div><p>{remoteOptIn ? "Enabled for this prototype session." : "Local fixture only. Nothing connects automatically."}</p><small>{status === "error" ? "Last refresh failed" : "Ready · read only"}</small></div>
  </aside>;
}

function Hero({ workspace, status, refresh }) {
  const copy = workspace === "history" ? ["History archive", "WORKSPACE / ARCHIVE", "Search past events with an explicit time boundary."] : workspace === "reading" ? ["Reading list", "WORKSPACE / LIBRARY", "Saved and read items stay in this local workspace."] : workspace === "hidden" ? ["Hidden", "WORKSPACE / HIDDEN", "Muted items remain recoverable and visible in their own view."] : ["Unified feed", "WORKSPACE / LIVE DISCOVERY", "One list for sources, time, filters, and reading actions."];
  return <section className="surface hero-panel"><div className="hero-copy"><div className="eyebrow">{copy[1]}</div><h1>{copy[0]}</h1><p>{copy[2]}</p><div className="hero-pills"><span className="pill blue"><i /> Read-only mode</span><span className="pill">Local fixture · {status === "loading" ? "refreshing" : "ready"}</span></div></div><button className="primary-button refresh" onClick={refresh}><span>↻</span> Refresh</button></section>;
}

function Toolbar({ workspace, scope, setScope, source, setSource, category, setCategory, sources, categories, clearFilters, remoteOptIn, setRemoteOptIn, status, setStatus }) {
  return <section className="surface toolbar-panel">
    {workspace === "feed" && <div className="scope-row"><span className="toolbar-title">Scope</span>{SCOPES.map((item) => <button key={item} className={scope === item ? "scope active" : "scope"} onClick={() => setScope(item)}>{item}</button>)}</div>}
    <div className="filter-row"><span className="toolbar-title">Filters</span><select value={source} onChange={(event) => setSource(event.target.value)} aria-label="Filter by source"><option value="all">All sources</option>{sources.map((item) => <option key={item} value={item}>{item}</option>)}</select><select value={category} onChange={(event) => setCategory(event.target.value)} aria-label="Filter by category"><option value="all">All categories</option>{categories.map((item) => <option key={item} value={item}>{item}</option>)}</select><button className="quiet-button" onClick={clearFilters}>Clear</button><button className="quiet-button" onClick={() => setStatus(status === "error" ? "ready" : "error")}>{status === "error" ? "Retry" : "Simulate error"}</button></div>
    <div className="remote-row"><span>Remote access is opt-in and stays off by default.</span><button className={remoteOptIn ? "quiet-button selected" : "quiet-button"} onClick={() => setRemoteOptIn(!remoteOptIn)}>{remoteOptIn ? "Opt-in enabled" : "Enable opt-in"}</button></div>
  </section>;
}

function ArticleList({ articles, selectedId, setSelectedId, states, updateSet }) {
  return <section className="surface list-panel"><div className="list-header"><strong>{articles.length} visible</strong><span>Latest first · ↑ ↓ select · Enter open</span></div>{articles.length ? articles.map((article) => <article key={article.id} className={`article-row ${selectedId === article.id ? "selected" : ""}`} onClick={() => setSelectedId(article.id)}><div className="article-main"><button className="article-title" onClick={(event) => { event.stopPropagation(); setSelectedId(article.id); }}>{article.title}</button><div className="article-meta"><span>{article.source}</span><span>{article.category}</span><span>{article.age}</span>{states.read.has(article.id) && <span>Read</span>}</div></div><div className="article-actions"><button className={states.saved.has(article.id) ? "row-action active" : "row-action"} onClick={(event) => { event.stopPropagation(); updateSet("saved", article.id); }} aria-label={`Save ${article.title}`}>★</button><button className={states.read.has(article.id) ? "row-action active" : "row-action"} onClick={(event) => { event.stopPropagation(); updateSet("read", article.id); }} aria-label={`Mark ${article.title} read`}>✓</button><button className={states.hidden.has(article.id) ? "row-action active" : "row-action"} onClick={(event) => { event.stopPropagation(); updateSet("hidden", article.id); }} aria-label={`Hide ${article.title}`}>×</button></div></article>) : <div className="empty-state"><strong>No matching articles</strong><span>Clear a filter or search another source.</span></div>}</section>;
}

function Detail({ article, states, updateSet, setStatus }) {
  if (!article) return <section className="surface detail-panel empty-state"><strong>No article selected</strong><span>Use ↑ or ↓ to select a row.</span></section>;
  return <section className="surface detail-panel"><div className="panel-title"><span>Article detail</span><span className="detail-status">{states.read.has(article.id) ? "Read" : "Unread"}</span></div><div className="detail-source">Source · {article.source}</div><h2>{article.title}</h2><p>{article.summary}</p><div className="detail-lines"><span>Published · {article.age}</span><span>Article ID · {article.id}</span><span>Status · {states.saved.has(article.id) ? "Saved" : "Not saved"}</span></div><div className="detail-actions"><button className="primary-button" onClick={() => setStatus(`Ready to open “${article.title}” in the external browser.`)}>↗ Open article</button><button className="quiet-button" onClick={() => updateSet("saved", article.id)}>{states.saved.has(article.id) ? "Unsave" : "Save"}</button><button className="quiet-button" onClick={() => updateSet("read", article.id)}>{states.read.has(article.id) ? "Mark unread" : "Mark read"}</button></div></section>;
}

function ReadingState({ states }) {
  return <section className="surface stats-panel"><div className="panel-title"><span>Reading state</span></div><div className="state-grid"><span>Saved <b>{states.saved.size}</b></span><span>Read <b>{states.read.size}</b></span><span>Hidden <b>{states.hidden.size}</b></span></div></section>;
}

function SourceDistribution({ articles }) {
  const distribution = Object.entries(articles.reduce((result, article) => ({ ...result, [article.source]: (result[article.source] || 0) + 1 }), {}));
  return <section className="surface stats-panel"><div className="panel-title"><span>Source distribution</span><span className="detail-status">{articles.length} visible</span></div><div className="distribution">{distribution.length ? distribution.map(([source, count]) => <span key={source}><b>{source}</b><em>{count}</em></span>) : <span className="muted">No sources in this view.</span>}</div></section>;
}
