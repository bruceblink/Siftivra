import { useEffect, useMemo, useState } from "react";
import "./styles.css";

const articles = [
  { id: "rust-01", title: "Rust 1.100 稳定版带来新的工具链体验", source: "Rust Blog", category: "技术", time: "12 分钟前", summary: "围绕稳定工具链、编译器诊断和开发体验的更新摘要。", url: "https://blog.rust-lang.org/" },
  { id: "hn-02", title: "Rust Needs to Decentralize", source: "Hacker News", category: "综合", time: "28 分钟前", summary: "一篇讨论社区结构、项目治理和长期可持续性的文章。", url: "https://news.ycombinator.com/" },
  { id: "tech-03", title: "本地优先应用如何处理缓存、阅读状态和恢复", source: "少数派", category: "技术", time: "1 小时前", summary: "从离线快照到跨设备阅读状态，拆解本地优先产品的设计取舍。", url: "https://sspai.com/" },
  { id: "world-04", title: "今日值得关注的全球科技动态", source: "端传媒", category: "世界", time: "2 小时前", summary: "整理今天影响技术行业和普通用户的几条重要消息。", url: "https://theinitium.com/" },
  { id: "finance-05", title: "数据基础设施正在重新定义团队协作", source: "36氪", category: "财经", time: "3 小时前", summary: "从数据质量、工作流和知识沉淀看团队效率的变化。", url: "https://36kr.com/" },
  { id: "read-06", title: "从 RSS 到统一资讯工作台的产品演进", source: "Siftivra Notes", category: "技术", time: "昨天", summary: "设计一个可验证、可恢复、尊重用户阅读节奏的资讯产品。", url: "https://example.test/siftivra" },
  { id: "news-07", title: "构建可解释的信息筛选体验", source: "Hacker News", category: "综合", time: "昨天", summary: "筛选条件、来源分布和结果状态需要一起呈现，帮助用户理解当前列表。", url: "https://news.ycombinator.com/" },
  { id: "news-08", title: "离线阅读状态的边界设计", source: "少数派", category: "技术", time: "2 天前", summary: "缓存清理不应改变用户的已读、收藏和隐藏状态。", url: "https://sspai.com/" },
];
const navItems = [["feed", "◈", "Feed"], ["archive", "⌕", "历史档案"], ["reading", "▣", "阅读列表"]];
const scopes = [["focus", "关注"], ["hottest", "热门"], ["realtime", "实时"], ["broad", "综合"]];
const sources = ["Rust Blog", "Hacker News", "少数派", "端传媒", "36氪", "Siftivra Notes"];
const categories = ["技术", "综合", "世界", "财经"];

export function App() {
  const [nav, setNav] = useState("feed");
  const [scope, setScope] = useState("hottest");
  const [query, setQuery] = useState("");
  const [time, setTime] = useState("24h");
  const [source, setSource] = useState("all");
  const [category, setCategory] = useState("all");
  const [selected, setSelected] = useState("rust-01");
  const [read, setRead] = useState(new Set(["read-06"]));
  const [saved, setSaved] = useState(new Set(["tech-03"]));
  const [hidden, setHidden] = useState(new Set());
  const [status, setStatus] = useState("ready");
  const [dark, setDark] = useState(false);

  const visible = useMemo(() => articles.filter((article) => {
    if (hidden.has(article.id)) return false;
    const haystack = `${article.title} ${article.source} ${article.category}`.toLowerCase();
    return (!query || haystack.includes(query.toLowerCase())) &&
      (source === "all" || article.source === source) &&
      (category === "all" || article.category === category);
  }), [category, hidden, query, source]);
  const selectedArticle = articles.find((article) => article.id === selected) || visible[0];

  useEffect(() => {
    function handleKeyDown(event) {
      if (["INPUT", "SELECT", "TEXTAREA"].includes(event.target.tagName)) return;
      if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
      if (!visible.length) return;
      event.preventDefault();
      const current = visible.findIndex((article) => article.id === selected);
      const next = event.key === "ArrowDown"
        ? Math.min(current + 1, visible.length - 1)
        : Math.max(current - 1, 0);
      setSelected(visible[next].id);
    }
    document.addEventListener("keydown", handleKeyDown);
    return () => document.removeEventListener("keydown", handleKeyDown);
  }, [selected, visible]);

  function toggle(set, id, setter) {
    const next = new Set(set);
    next.has(id) ? next.delete(id) : next.add(id);
    setter(next);
  }
  function refresh() {
    setStatus("loading");
    window.setTimeout(() => setStatus("ready"), 650);
  }

  return (
    <div className={dark ? "prototype dark" : "prototype"}>
      <Sidebar nav={nav} setNav={setNav} status={status} />
      <main className="main">
        <div className="mobile-nav" aria-label="移动导航">
          {navItems.map(([id, icon, label]) => <button key={id} className={`nav-button ${nav === id ? "active" : ""}`} onClick={() => setNav(id)}>{icon} {label}</button>)}
        </div>
        <header className="topbar">
          <label className="global-search"><span>⌕</span><input value={query} onChange={(event) => setQuery(event.target.value)} placeholder="搜索标题、来源或关键词" aria-label="搜索标题、来源或关键词" /></label>
          <button className="icon-button" onClick={() => setDark(!dark)} title="切换主题">{dark ? "☀" : "☾"}</button>
        </header>
        <div className="workspace">
          <section className="content">
            {nav === "archive" ? <Archive {...{ query, setQuery, source, setSource, visible, selected, setSelected, read, saved, hidden, toggle, setRead, setSaved, setHidden }} /> : nav === "reading" ? <Reading {...{ selected, setSelected, read, saved, hidden, toggle, setRead, setSaved, setHidden }} /> : <Feed {...{ scope, setScope, time, setTime, source, setSource, category, setCategory, visible, selected, setSelected, read, saved, hidden, toggle, setRead, setSaved, setHidden, status, setStatus, refresh }} />}
          </section>
          <aside className="right-rail"><Detail article={selectedArticle} read={read} saved={saved} setRead={setRead} setSaved={setSaved} /><Stats items={visible} category={category} source={source} setCategory={setCategory} setSource={setSource} /></aside>
        </div>
      </main>
    </div>
  );
}

function Sidebar({ nav, setNav, status }) {
  return <aside className="sidebar">
    <div className="brand"><div className="brand-mark">S</div><div><strong>Siftivra</strong><small>Discover what matters</small></div></div>
    <nav className="nav-group" aria-label="主要导航"><div className="nav-label">工作台</div>{navItems.map(([id, icon, label]) => <button key={id} className={`nav-button ${nav === id ? "active" : ""}`} onClick={() => setNav(id)}><span className="nav-icon">{icon}</span>{label}</button>)}</nav>
    <div className="side-status"><b>LatestNews</b><br /><span>{status === "error" ? "连接失败，需要重试" : status === "loading" ? "正在更新远端索引" : "已连接 · 只读模式"}</span></div>
    <div className="side-status">原型参考<br /><b>LatestNews Feed / Archive</b><br /><span>桌面工作台方向</span></div>
  </aside>;
}

function Hero({ title, eyebrow, desc, refresh }) { return <div className="surface hero"><div className="hero-head"><div><div className="eyebrow">{eyebrow}</div><h1>{title}</h1><p>{desc}</p></div><button className="primary-button" onClick={refresh}>↻ 刷新</button></div><div className="pills"><span className="pill ok">● 只读连接</span><span className="pill">{articles.length} 条演示内容</span></div></div>; }

function Feed(props) {
  const { scope, setScope, time, setTime, source, setSource, category, setCategory, visible, selected, setSelected, read, saved, hidden, toggle, setRead, setSaved, setHidden, status, setStatus, refresh, setQuery } = props;
  return <><Hero title="统一 Feed" eyebrow="工作台 / 实时发现" desc="沿用 LatestNews 的 Feed 结构，用统一列表承载来源、分类、时间和阅读动作" refresh={refresh} /><div className="surface toolbar"><div className="scope-row">{scopes.map(([id, label]) => <button key={id} className={`scope ${scope === id ? "active" : ""}`} onClick={() => setScope(id)}>{label}</button>)}</div><div className="filter-row"><span className="filter-label">筛选</span><select value={time} onChange={(event) => setTime(event.target.value)}><option value="24h">过去 24 小时</option><option value="3d">过去 3 天</option><option value="all">不限时间</option></select><select value={source} onChange={(event) => setSource(event.target.value)}><option value="all">全部来源</option>{sources.map((item) => <option key={item}>{item}</option>)}</select><select value={category} onChange={(event) => setCategory(event.target.value)}><option value="all">全部分类</option>{categories.map((item) => <option key={item}>{item}</option>)}</select><div className="filter-actions"><button className="ghost-button" onClick={() => { setSource("all"); setCategory("all"); setQuery(""); }}>清除条件</button><button className="ghost-button" onClick={() => setStatus(status === "error" ? "ready" : "error")}>{status === "error" ? "恢复连接" : "模拟错误"}</button></div></div>{status === "error" && <div className="notice error">读取失败。已保留当前列表，可以重试。</div>}{status === "loading" && <div className="notice">正在更新来源和缓存状态…</div>}</div><ArticleList {...{ visible, selected, setSelected, read, saved, hidden, toggle, setRead, setSaved, setHidden }} /></>;
}
function Archive(props) { const { query, setQuery, source, setSource, visible, selected, setSelected, read, saved, hidden, toggle, setRead, setSaved, setHidden } = props; return <><Hero title="历史档案" eyebrow="工作台 / Archive" desc="复用 LatestNews Archive 的查询表单和结果状态，连接远端已注册文章" refresh={() => undefined} /><div className="surface toolbar"><form className="archive-form" onSubmit={(event) => event.preventDefault()}><input value={query} onChange={(event) => setQuery(event.target.value)} placeholder="输入历史新闻关键词" aria-label="历史关键词" /><select value={source} onChange={(event) => setSource(event.target.value)}><option value="all">全部来源</option>{sources.map((item) => <option key={item}>{item}</option>)}</select><button className="primary-button">检索历史文章</button></form><div className="notice">原型状态：远端历史查询、空结果、失败重试和事件详情都在同一工作台中呈现。</div></div><ArticleList {...{ visible, selected, setSelected, read, saved, hidden, toggle, setRead, setSaved, setHidden }} /></>; }
function Reading(props) { const { selected, setSelected, read, saved, hidden, toggle, setRead, setSaved, setHidden } = props; const visible = articles.filter((article) => saved.has(article.id) || read.has(article.id)); return <><Hero title="阅读列表" eyebrow="工作台 / Library" desc="将已读、收藏和隐藏状态放在本地工作台中，保持清晰的恢复边界" refresh={() => undefined} /><div className="surface toolbar"><div className="scope-row"><button className="scope active">收藏 {saved.size}</button><button className="scope">已读 {read.size}</button><button className="scope">隐藏 {hidden.size}</button></div><div className="notice">阅读状态属于 Siftivra profile，不会写入 LatestNews。</div></div><ArticleList {...{ visible, selected, setSelected, read, saved, hidden, toggle, setRead, setSaved, setHidden }} /></>; }
function ArticleList({ visible, selected, setSelected, read, saved, hidden, toggle, setRead, setSaved, setHidden }) { return <div className="surface list-panel"><div className="list-head"><span>已显示 {visible.length} / {articles.length} 条</span><span>排序：最新优先</span></div>{visible.length ? visible.map((article) => <article key={article.id} className={`article ${selected === article.id ? "selected" : ""} ${read.has(article.id) ? "is-read" : ""}`}><div><button className="article-title" onClick={() => setSelected(article.id)}>{article.title}</button><div className="article-meta"><span>{article.source}</span><span>{article.category}</span><span>{article.time}</span>{read.has(article.id) && <span>已读</span>}</div></div><div className="article-actions"><button className={`mini-button ${read.has(article.id) ? "active" : ""}`} onClick={() => toggle(read, article.id, setRead)} title="标记已读">✓</button><button className={`mini-button ${saved.has(article.id) ? "active" : ""}`} onClick={() => toggle(saved, article.id, setSaved)} title="收藏">★</button><button className="mini-button" onClick={() => toggle(hidden, article.id, setHidden)} title="隐藏">×</button></div></article>) : <div className="empty"><strong>没有匹配内容</strong>调整关键词、来源或分类后再试。</div>}</div>; }
function Detail({ article, read, saved, setRead, setSaved }) { if (!article) return <section className="surface side-panel detail"><div className="empty">选择一篇文章查看详情</div></section>; const change = (set, setter) => { const next = new Set(set); next.has(article.id) ? next.delete(article.id) : next.add(article.id); setter(next); }; return <section className="surface side-panel detail"><div className="side-title"><span>文章详情</span><small>{read.has(article.id) ? "已读" : "未读"}</small></div><div className="detail-kicker">{article.source} · {article.category}</div><h2>{article.title}</h2><p>{article.summary}</p><div className="detail-meta"><span>发布时间　{article.time}</span><span>文章 ID　{article.id}</span><span>状态　{saved.has(article.id) ? "已收藏" : "未收藏"} / {read.has(article.id) ? "已读" : "未读"}</span></div><div className="detail-actions"><a className="primary-button" href={article.url} target="_blank" rel="noreferrer">↗ 打开文章</a><button className="ghost-button" onClick={() => change(read, setRead)}>{read.has(article.id) ? "标为未读" : "标记已读"}</button><button className="ghost-button" onClick={() => change(saved, setSaved)}>{saved.has(article.id) ? "取消收藏" : "收藏"}</button></div></section>; }
function Stats({ items, category, source, setCategory, setSource }) { const count = (key) => Object.entries(items.reduce((acc, item) => { acc[item[key]] = (acc[item[key]] || 0) + 1; return acc; }, {})); return <><section className="surface side-panel"><div className="side-title"><span>分类分布</span><small>{items.length} 条</small></div><div className="stat-list"><button className={`stat-button ${category === "all" ? "active" : ""}`} onClick={() => setCategory("all")}><span>全部分类</span><b className="count">{items.length}</b></button>{count("category").map(([key, value]) => <button key={key} className={`stat-button ${category === key ? "active" : ""}`} onClick={() => setCategory(key)}><span>{key}</span><b className="count">{value}</b></button>)}</div></section><section className="surface side-panel"><div className="side-title"><span>来源分布</span><small>当前结果</small></div><div className="stat-list">{count("source").map(([key, value]) => <button key={key} className={`stat-button ${source === key ? "active" : ""}`} onClick={() => setSource(key)}><span>{key}</span><b className="count">{value}</b></button>)}</div></section></>; }
