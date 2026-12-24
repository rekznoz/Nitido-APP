"""Writes docs/OPTIMIZACIONES.md and docs/DEPENDENCIAS.md from the rules and lock files.

Run from the repository root after changing a rule or a dependency: python scripts/gen-docs.py
"""
import json
import pathlib
import subprocess
import tomllib

RULES = pathlib.Path("crates/core/rules")


def load(name):
    with open(RULES / f"{name}.toml", "rb") as file:
        return tomllib.load(file)


def cell(text):
    return str(text).replace("|", "\\|").replace("\n", " ")


def table(head, rows):
    lines = ["| " + " | ".join(head) + " |", "|" + " --- |" * len(head)]
    lines += ["| " + " | ".join(cell(c) for c in row) + " |" for row in rows]
    return "\n".join(lines) + "\n"


def optimizations():
    out = ["# Catálogo de optimizaciones\n",
           "Generado por `scripts/gen-docs.py` a partir de `crates/core/rules`. No editar a mano.\n"]

    out.append("## Limpieza\n\nBorrado definitivo, con vista previa y confirmación.\n")
    out.append(table(["Regla", "Qué borra", "Antigüedad mínima", "Fuente"], [
        (r["name"]["es"], r["info"]["es"], f"{r.get('min_age_hours', 0)} h", r["source"])
        for r in load("cleanup")["rule"]]))

    for file, title in (("privacy", "Privacidad"), ("personalize", "Personalización")):
        out.append(f"\n## {title}\n\nReversible desde el historial, que guarda el valor anterior.\n")
        for s in load(file)["setting"]:
            keys = "; ".join(
                f"`{'HKLM' if v['hive'] == 'machine' else 'HKCU'}\\{v['key']}` → `{v['name']}` = `{v['private']}`"
                for v in s["values"])
            out.append(f"### {s['name']['es']}\n\n{s['description']['es']}\n\n"
                       f"- Consecuencias: {s['effect']['es']}\n- Riesgo: {s['risk']}\n"
                       f"- Cambia: {keys}\n- Fuente: {s['source']['es']}\n")

    out.append("\n## Servicios de Windows que se pueden pasar a otro tipo de inicio\n")
    out.append(table(["Servicio", "Para qué sirve", "Sugerido", "Consecuencias"], [
        (s["name"], s["info"]["es"], s["suggested"], s["effect"]["es"])
        for s in load("services")["service"]]))

    out.append("\n## Perfiles\n")
    out.append(table(["Perfil", "Para qué", "Cambios"], [
        (p["name"]["es"], p["info"]["es"], len(p["changes"])) for p in load("profiles")["profile"]]))

    bloat = load("bloat")
    out.append("\n## Aplicaciones prescindibles\n\nSolo se proponen; desinstalar no es reversible.\n")
    out.append(table(["Coincidencia", "Perfil", "Motivo"], [
        (a["match"], a["level"], a["info"]["es"]) for a in bloat["app"]]))
    out.append("\n## Utilidades que conviene conservar\n")
    out.append(table(["Coincidencia", "Motivo"], [(k["match"], k["info"]["es"]) for k in bloat["keep"]]))
    return "\n".join(out)


def dependencies():
    run = lambda *a: json.loads(subprocess.run(a, capture_output=True, check=True, encoding="utf-8", shell=a[0] == "pnpm").stdout)
    meta = run("cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc")
    own = {p["name"] for p in meta["packages"] if p["id"] in meta["workspace_members"]}
    direct = {d["name"] for p in meta["packages"] if p["name"] in own for d in p["dependencies"]} - own
    used = {n["id"] for n in meta["resolve"]["nodes"]} - set(meta["workspace_members"])
    packages = sorted((p for p in meta["packages"] if p["id"] in used), key=lambda p: p["name"])

    npm = sorted((p["name"], ", ".join(p["versions"]), licence)
                 for licence, group in run("pnpm", "licenses", "list", "--json", "--prod").items()
                 for p in group)

    return "\n".join([
        "# Inventario de dependencias\n",
        "Generado por `scripts/gen-docs.py`. Versiones fijadas en `Cargo.lock` y `pnpm-lock.yaml`.\n",
        "## Rust: directas\n",
        table(["Crate", "Versión", "Licencia"],
              [(p["name"], p["version"], p["license"]) for p in packages if p["name"] in direct]),
        "## Rust: transitivas (Windows x64)\n",
        table(["Crate", "Versión", "Licencia"],
              [(p["name"], p["version"], p["license"]) for p in packages if p["name"] not in direct]),
        "## JavaScript incluido en la aplicación\n",
        table(["Paquete", "Versión", "Licencia"], npm),
    ])


for name, text in (("OPTIMIZACIONES", optimizations()), ("DEPENDENCIAS", dependencies())):
    pathlib.Path(f"docs/{name}.md").write_text(text, encoding="utf-8", newline="\n")
