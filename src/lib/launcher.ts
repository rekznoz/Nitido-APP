import type { LauncherApp, Layout } from "./api";

export type Tile = { kind: "app"; app: LauncherApp } | { kind: "folder"; name: string; apps: LauncherApp[] };

/** Apps in the user's order; those never moved keep their alphabetical place after them. */
export function ordered(apps: LauncherApp[], order: string[]): LauncherApp[] {
  const position = new Map(order.map((id, index) => [id, index]));
  return [...apps].sort((a, b) => (position.get(a.id) ?? order.length) - (position.get(b.id) ?? order.length));
}

/** What the grid shows: favorites first, folders where their first app would be. A search looks
 *  everywhere except hidden apps. */
export function tiles(apps: LauncherApp[], layout: Layout, search: string, folder: string | null): Tile[] {
  const visible = ordered(apps, layout.order).filter((a) => !layout.hidden.includes(a.id));
  const needle = search.trim().toLowerCase();
  const tile = (app: LauncherApp): Tile => ({ kind: "app", app });
  if (needle) return visible.filter((a) => a.name.toLowerCase().includes(needle)).map(tile);
  if (folder) return visible.filter((a) => layout.folders[a.id] === folder).map(tile);
  const favorite = (a: LauncherApp) => layout.favorites.includes(a.id);
  const result: Tile[] = visible.filter(favorite).map(tile);
  const folders = new Map<string, LauncherApp[]>();
  for (const app of visible.filter((a) => !favorite(a))) {
    const name = layout.folders[app.id];
    if (!name) result.push(tile(app));
    else if (folders.has(name)) folders.get(name)!.push(app);
    else {
      const members = [app];
      folders.set(name, members);
      result.push({ kind: "folder", name, apps: members });
    }
  }
  return result;
}

/** The full order after dropping `moved` where `target` is. */
export function move(apps: LauncherApp[], order: string[], moved: string, target: string): string[] {
  const ids = ordered(apps, order).map((a) => a.id);
  const from = ids.indexOf(moved);
  const to = ids.indexOf(target);
  if (from < 0 || to < 0) return ids;
  ids.splice(from, 1);
  ids.splice(to, 0, moved);
  return ids;
}
