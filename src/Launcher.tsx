import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { api, type LauncherApp, type LauncherConfig, type Layout } from "./lib/api";
import { move, tiles, type Tile } from "./lib/launcher";
import { useStore, useT } from "./lib/store";

const BACKGROUNDS = {
  dark: "bg-[#101216]/97 text-white",
  light: "bg-[#eef1f4]/97 text-black",
  blue: "bg-gradient-to-br from-[#0b1d3a] to-[#14508a] text-white",
  green: "bg-gradient-to-br from-[#0a241d] to-[#14705a] text-white",
  purple: "bg-gradient-to-br from-[#1d1036] to-[#5a2f8c] text-white",
};

export default function Launcher() {
  const t = useT();
  const [config, setConfig] = useState<LauncherConfig>();
  const [apps, setApps] = useState<LauncherApp[]>([]);
  const [icons, setIcons] = useState<Record<string, string | null>>({});
  const [search, setSearch] = useState("");
  const [folder, setFolder] = useState<string | null>(null);
  const [page, setPage] = useState(0);
  const [selected, setSelected] = useState(0);
  const [menu, setMenu] = useState<{ app: LauncherApp; x: number; y: number }>();
  const dragged = useRef<string>(undefined);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    api.getSettings().then((settings) => useStore.setState({ settings })).catch(() => {});
    api.launcherConfig().then((v) => setConfig(v.config)).catch(() => api.closeLauncher());
    api.launcherApps().then(setApps).catch(() => {});
  }, []);

  const shown = useMemo(() => (config ? tiles(apps, config.layout, search, folder) : []), [apps, config, search, folder]);
  const perPage = config ? config.columns * config.rows : 1;
  const pages = Math.max(1, Math.ceil(shown.length / perPage));
  const current = Math.min(page, pages - 1);
  const visible = shown.slice(current * perPage, (current + 1) * perPage);

  // Icons only for what is on screen.
  const wanted = visible.flatMap((tile) => (tile.kind === "app" ? [tile.app] : tile.apps.slice(0, 4))).map((a) => a.id).filter((id) => !(id in icons));
  const wantedKey = wanted.join("|");
  useEffect(() => {
    if (wanted.length) api.launcherIcons(wanted.slice(0, 200)).then((found) => setIcons((old) => ({ ...old, ...found }))).catch(() => {});
  }, [wantedKey]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => { setPage(0); setSelected(0); }, [search, folder]);

  if (!config) return null;

  const change = (layout: Partial<Layout>) => {
    const next = { ...config, layout: { ...config.layout, ...layout } };
    setConfig(next);
    api.saveLayout(next.layout).catch(() => {});
    setMenu(undefined);
  };
  const open = (tile: Tile) => {
    if (tile.kind === "folder") { setFolder(tile.name); setSearch(""); }
    else api.launch(tile.app.id).catch(() => {});
  };

  function key(event: KeyboardEvent) {
    const steps: Record<string, number> = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: config!.columns, ArrowUp: -config!.columns };
    if (event.key === "Escape") {
      if (menu) setMenu(undefined);
      else if (folder) setFolder(null);
      else if (search) setSearch("");
      else api.closeLauncher();
    } else if (event.key === "Enter" && visible[selected]) {
      open(visible[selected]);
    } else if (event.key in steps) {
      event.preventDefault();
      const next = selected + steps[event.key];
      if (next >= 0 && next < visible.length) setSelected(next);
      else if (next >= visible.length && current < pages - 1) { setPage(current + 1); setSelected(0); }
      else if (next < 0 && current > 0) { setPage(current - 1); setSelected(0); }
    } else if (event.key === "PageDown") {
      setPage(Math.min(current + 1, pages - 1));
    } else if (event.key === "PageUp") {
      setPage(Math.max(current - 1, 0));
    }
  }

  const image = (id: string, pixels: number) =>
    icons[id] ? <img src={icons[id]!} alt="" width={pixels} height={pixels} draggable={false} />
      : <span style={{ width: pixels, height: pixels }} className="rounded-lg bg-white/15" />;
  const isFavorite = menu && config.layout.favorites.includes(menu.app.id);

  return (
    <div className={`flex h-screen select-none flex-col items-center gap-4 p-8 ${BACKGROUNDS[config.background]}`}
      onKeyDown={key} onClick={() => { setMenu(undefined); input.current?.focus(); }} onContextMenu={(e) => e.preventDefault()}>
      <input ref={input} autoFocus value={search} onChange={(e) => setSearch(e.target.value)} placeholder={t("launch.search")} aria-label={t("launch.search")}
        className="w-full max-w-xl rounded-full border border-current/30 bg-current/5 px-5 py-2 text-center text-lg outline-none" />
      {folder && (
        <button type="button" onClick={() => setFolder(null)} className="text-lg font-semibold">‹ {folder}</button>
      )}
      <div className="grid min-h-0 w-full flex-1 gap-2" onWheel={(e) => setPage(Math.max(0, Math.min(pages - 1, current + Math.sign(e.deltaY))))}
        style={{ gridTemplateColumns: `repeat(${config.columns}, minmax(0, 1fr))`, gridTemplateRows: `repeat(${config.rows}, minmax(0, 1fr))` }}>
        {visible.map((tile, index) => {
          const name = tile.kind === "app" ? tile.app.name : tile.name;
          return (
            <button key={tile.kind === "app" ? tile.app.id : `folder:${tile.name}`} type="button" title={name} aria-label={name}
              draggable={tile.kind === "app" && !search}
              onDragStart={() => { if (tile.kind === "app") dragged.current = tile.app.id; }}
              onDragOver={(e) => e.preventDefault()}
              onDrop={() => {
                if (!dragged.current) return;
                if (tile.kind === "folder") change({ folders: { ...config.layout.folders, [dragged.current]: tile.name } });
                else change({ order: move(apps, config.layout.order, dragged.current, tile.app.id) });
                dragged.current = undefined;
              }}
              onClick={(e) => { e.stopPropagation(); open(tile); }}
              onMouseEnter={() => setSelected(index)}
              onContextMenu={(e) => { e.preventDefault(); if (tile.kind === "app") setMenu({ app: tile.app, x: e.clientX, y: e.clientY }); }}
              className={`flex min-h-0 min-w-0 flex-col items-center justify-center gap-2 rounded-2xl p-1 transition ${index === selected ? "bg-current/15" : ""}`}>
              {tile.kind === "app" ? image(tile.app.id, config.iconSize) : (
                <span style={{ width: config.iconSize, height: config.iconSize }} className="grid grid-cols-2 place-items-center gap-0.5 rounded-xl bg-current/15 p-1">
                  {tile.apps.slice(0, 4).map((a) => <span key={a.id}>{image(a.id, Math.floor(config.iconSize / 2) - 6)}</span>)}
                </span>
              )}
              {config.labels && <span className="line-clamp-2 max-w-full break-words text-center">{name}</span>}
            </button>
          );
        })}
      </div>
      <div className="flex items-center gap-2">
        {pages > 1 && Array.from({ length: pages }, (_, i) => (
          <button key={i} type="button" aria-label={`${i + 1}`} onClick={() => setPage(i)} className={`size-2.5 rounded-full bg-current ${i === current ? "" : "opacity-35"}`} />
        ))}
        {config.layout.hidden.length > 0 && (
          <button type="button" className="ml-4 text-xs opacity-70" onClick={() => change({ hidden: [] })}>{t("launch.showHidden", { n: config.layout.hidden.length })}</button>
        )}
      </div>

      {menu && (
        <div className="fixed flex w-60 flex-col rounded-lg border border-border bg-surface p-1 text-left text-fg shadow-2xl"
          style={{ left: Math.min(menu.x, window.innerWidth - 250), top: Math.min(menu.y, window.innerHeight - 190) }} onClick={(e) => e.stopPropagation()}>
          <button type="button" className="rounded px-2 py-1.5 text-left hover:bg-border"
            onClick={() => change({ favorites: isFavorite ? config.layout.favorites.filter((i) => i !== menu.app.id) : [...config.layout.favorites, menu.app.id] })}>
            {t(isFavorite ? "launch.unfavorite" : "launch.favorite")}
          </button>
          <button type="button" className="rounded px-2 py-1.5 text-left hover:bg-border" onClick={() => change({ hidden: [...config.layout.hidden, menu.app.id] })}>{t("launch.hide")}</button>
          <form className="border-t border-border p-2" onSubmit={(e) => {
            e.preventDefault();
            const name = new FormData(e.currentTarget).get("folder")!.toString().trim();
            const folders = { ...config.layout.folders };
            if (name) folders[menu.app.id] = name; else delete folders[menu.app.id];
            change({ folders });
          }}>
            <label className="text-xs text-muted" htmlFor="folder">{t("launch.folder")}</label>
            <input id="folder" name="folder" maxLength={40} defaultValue={config.layout.folders[menu.app.id] ?? ""} onKeyDown={(e) => e.stopPropagation()}
              className="w-full rounded border border-border bg-bg px-2 py-1" />
          </form>
        </div>
      )}
    </div>
  );
}
