# Cómo contribuir

Lee antes [AGENTS.md](AGENTS.md): sus reglas valen para cualquier cambio.

1. Abre una incidencia describiendo el problema antes de un cambio grande.
2. Una optimización nueva necesita una fuente técnica, una forma de comprobarla y, si cambia algo, una forma de revertirlo. Si no es reversible, la interfaz debe decirlo.
3. No se aceptan optimizaciones sin beneficio medible.
4. Antes de enviar el cambio:

```powershell
cargo fmt --all --check
```

```powershell
cargo clippy --workspace --all-targets -- -D warnings
```

```powershell
cargo test --workspace
```

```powershell
pnpm test
```

```powershell
pnpm build
```

Si tocas reglas o dependencias, regenera la documentación:

```powershell
python scripts/gen-docs.py
```

La prueba de extremo a extremo abre la aplicación y recorre sus páginas sin cambiar nada. Necesita el escritorio desbloqueado y ninguna copia de Nítido abierta:

```powershell
powershell -ExecutionPolicy Bypass -File tests/e2e/smoke.ps1 -Exe <ruta a nitido.exe>
```

Las mediciones de las operaciones de lectura:

```powershell
cargo test --release -p nitido-core --test bench -- --ignored --nocapture
```
