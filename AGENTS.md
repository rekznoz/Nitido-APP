# Instrucciones para agentes y colaboradores

- La lógica va en `crates/core`; `src-tauri` solo valida y delega; el frontend nunca envía rutas para borrar.
- Toda operación destructiva necesita vista previa, confirmación, registro en el historial y una prueba que demuestre lo que **no** toca.
- Todo borrado de archivos pasa por `safety::delete_file`.
- Una regla nueva va en `crates/core/rules/cleanup.toml` con una fuente técnica.
- Nunca: desactivar Defender, firewall, UAC o Windows Update; limpiar el registro; vaciar RAM; inventar métricas; mostrar botones sin función.
- Textos en `src/lib/i18n.ts` (español e inglés) o en la propia regla.
- Antes de dar algo por hecho: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `pnpm test`, `pnpm build`.
- Las carpetas de Windows salen de `folders`, nunca de variables de entorno.
- Si cambias reglas o dependencias: `python scripts/gen-docs.py`.
