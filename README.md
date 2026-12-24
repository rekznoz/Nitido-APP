# Nítido

Aplicación para optimizar Windows 10, Windows 11 y Windows Server 2025 (con Experiencia de escritorio; Server Core no). En Server solo se ha probado de forma automática, no en un servidor con roles en producción.

Mantenimiento de Windows 10 y 11 en Rust + Tauri 2: local, gratuito, sin cuentas ni telemetría. Nombre provisional. Versión 0.2.0, en desarrollo: ver [arquitectura y estado](docs/ARQUITECTURA.md) y [lo que no está verificado](docs/ARQUITECTURA.md#16-seguridad-pruebas-y-distribución).

## Qué hace hoy

- **Inicio:** equipo, Windows, procesador, tarjeta gráfica, memoria, red, discos, batería y procesos, en tiempo real.
- **Rendimiento:** procesador por núcleo, memoria, cada GPU, cada disco físico, adaptadores y conexiones.
- **Procesos:** lista, árbol y grupos por aplicación; CPU, memoria, E/S, GPU y conexiones; finalizar (con árbol), prioridad y afinidad reversibles, propiedades y firma digital. Los procesos críticos están protegidos.
- **Almacenamiento:** mapa por carpetas, archivos grandes y antiguos, duplicados por SHA-256, vacíos, tipos, aplicaciones, proyectos, exclusiones y CSV. Lo que quites va a la papelera.
- **Limpieza:** análisis, exclusión por archivo, simulación y borrado confirmado. Temporales, navegadores, Discord, shaders, miniaturas, informes de errores, Teams, Slack, Microsoft Store, cachés de npm, pnpm, Yarn, Bun, pip, Composer, Cargo y NuGet, y papelera. Las reglas están en [cleanup.toml](crates/core/rules/cleanup.toml), cada una con su fuente.
- **Arranque:** registro, carpetas, apps de la Store, tareas programadas y servicios de terceros; reversible.
- **Personalización, lanzador y teclado:** ajustes reversibles del Explorador y la barra de tareas, cuadrícula de aplicaciones a pantalla completa, atajos globales y cambio de teclas. Desactivados por defecto.
- **Mantenimiento:** SFC, DISM, comprobación y optimización de unidades, puntos de restauración, errores recurrentes, Windows Update, controladores, red y batería.
- **Privacidad, servicios y perfiles:** ajustes reversibles con vista previa, gestor de servicios y perfiles personalizables.
- **Aplicaciones:** inventario de programas y apps de la Store, desinstalación individual o por lotes, detección de restos, bloatware por perfiles y exportación.
- **Historial y restauración**, español e inglés, tema claro y oscuro.

Los cambios de arranque del equipo piden permiso por UAC. La limpieza de carpetas del sistema se delega en las herramientas de Windows.

## Instalar

`Nitido_<versión>_x64-setup.exe` instala para todo el equipo (pide administrador). El zip portable no instala nada, pero necesita WebView2, que Windows 11 ya incluye; si falta, el instalador lo descarga de Microsoft. Los archivos no están firmados: comprueba su huella con `SHA256SUMS.txt`.

```powershell
Get-FileHash .\Nitido_0.2.0_x64-setup.exe -Algorithm SHA256
```

No hay actualizaciones automáticas ni comprobación de versiones.

Windows 10 dejó de recibir parches de seguridad generales en octubre de 2025; la aplicación lo avisa y no sustituye a esas actualizaciones.

## Más documentación

[Optimizaciones](docs/OPTIMIZACIONES.md) · [Dependencias](docs/DEPENDENCIAS.md) · [Contribuir](CONTRIBUTING.md) · [Seguridad](SECURITY.md) · [Cambios](CHANGELOG.md)

## Compilar

Requiere Rust (MSVC), las Build Tools de Visual Studio, Node, pnpm y WebView2.

```powershell
pnpm install
```

```powershell
pnpm tauri dev
```

```powershell
pnpm tauri build --no-bundle
```

Instalador, zip portable y sumas, en `dist-release\`:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\release.ps1
```

## Pruebas

```powershell
cargo test --workspace
```

```powershell
cargo clippy --workspace --all-targets -- -D warnings
```

```powershell
pnpm test
```

Las pruebas crean archivos temporales, uniones y claves en `HKCU\Software\NitidoTests`, y las eliminan.

## Modo portable

Un archivo `portable.txt` junto a `nitido.exe` guarda ajustes e historial en `data\`. La caché de WebView2 sigue en el perfil del usuario.

## Licencia

[MIT](LICENSE)
