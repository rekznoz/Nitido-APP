import { describe, expect, it } from "vitest";
import { move, tiles } from "./launcher";

const apps = ["a", "b", "c", "d"].map((id) => ({ id, name: id.toUpperCase() }));
const layout = { order: [], hidden: ["d"], favorites: ["c"], folders: { b: "Games" } };

describe("launcher grid", () => {
  it("puts favorites first, groups folders and leaves hidden apps out", () => {
    const names = tiles(apps, layout, "", null).map((t) => (t.kind === "app" ? t.app.id : t.name));
    expect(names).toEqual(["c", "a", "Games"]);
  });
  it("searches inside folders but not among hidden apps", () => {
    expect(tiles(apps, layout, "b", null)).toHaveLength(1);
    expect(tiles(apps, layout, "d", null)).toHaveLength(0);
  });
  it("moves an app to another's place", () => {
    expect(move(apps, [], "d", "b")).toEqual(["a", "d", "b", "c"]);
  });
});
