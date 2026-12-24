# Nítido — arquitectura

Suite local de mantenimiento para Windows 10 y 11. Nombre provisional. Este documento describe el diseño completo; la sección 8 dice qué está implementado.

## 1. Arquitectura

```
React + TypeScript (WebView2, sin contenido remoto)
        │  IPC de Tauri 2: comandos con parámetros tipados; nunca rutas
src-tauri  (sin elevar): estado, validación, cancelación
        │
crates/core (Rust): reglas · seguridad de rutas · limpieza · arranque · sistema · procesos · rendimiento · almacenamiento · duplicados · arranque completo · aplicaciones · elevación · historial
        │
API de Windows (windows-sys), registro (winreg), sysinfo, SQLite

Elevación: el mismo ejecutable, lanzado por UAC con --elevated, hace una sola petición y sale
```

`core` no conoce Tauri y se prueba por sí solo. Los módulos futuros ( privacidad, servicios, mantenimiento, lanzador, teclado) son módulos nuevos de `core` o crates aparte. Lanzador y teclado, al necesitar quedar activos, serán procesos opcionales desactivados por defecto.

## 2. Directorios

```
crates/core/src/    lógica y pruebas
crates/core/rules/  reglas declarativas (TOML)
src-tauri/          ventana, comandos, permisos
src/                interfaz (pages, components, lib)
docs/
```

## 3. Dependencias

Rust: tauri 2, serde, serde_json, toml, rusqlite (SQLite incluido), windows-sys (parte de windows-rs), winreg, sysinfo, rayon (analizar reglas en paralelo), dirs, tempfile (pruebas). Tokio se usa a través del entorno asíncrono de Tauri.

Frontend: React, Vite, TypeScript, Tailwind CSS 4, componentes con el patrón de shadcn/ui sobre Radix, Lucide, Recharts, Zustand, Vitest.

Las versiones exactas quedan fijadas en `Cargo.lock` y `pnpm-lock.yaml`.

## 4. Modelo de seguridad

- La aplicación se ejecuta sin privilegios (`asInvoker`). Para cambiar entradas de arranque del equipo, se lanza a sí misma por UAC con `--elevated` y una petición de una lista cerrada (activar o restaurar una entrada, o aplicar o revertir cambios de privacidad, servicios y energía), que el proceso elevado vuelve a validar. La limpieza de carpetas del sistema sigue sin ejecutarse.
- **Límite conocido:** al ejecutarse desde una carpeta que el usuario puede escribir, otro programa del usuario podría sustituir el ejecutable o sus DLL antes de elevar. Se resuelve instalando en Program Files (fase 8).
- CSP estricta, sin contenido remoto, capacidades de Tauri limitadas a los comandos declarados.
- El frontend no envía rutas para analizar ni borrar: envía el identificador de un análisis y números de regla, carpeta o archivo. Solo se puede borrar lo que el propio backend encontró.
- Las reglas TOML solo pueden describir carpetas bajo bases conocidas, patrón, antigüedad y procesos que bloquean. No ejecutan código ni admiten `..` o rutas absolutas.
- Las raíces no pueden ser carpetas protegidas ni de documentos. No se siguen enlaces, uniones ni otros puntos de reanálisis.
- La antigüedad mínima exige que tanto la fecha de creación como la de modificación sean antiguas.
- El borrado se hace por identificador de archivo, tras comprobar su ruta real, tamaño y fecha; cambiar una carpeta por una unión no lo desvía.
- Un proceso se identifica por PID **y** hora de inicio: un PID reutilizado no recibe la orden.
- No se pueden finalizar ni ajustar los procesos críticos de Windows, los de antivirus y similares de la lista protegida, los que Windows no deja consultar, ni Nítido y su WebView2. La prioridad «tiempo real» no se ofrece.
- La firma digital se comprueba sin conexión (no consulta revocaciones). Un consumo alto se señala como tal, nunca como amenaza.
- No se tocan Defender, firewall, UAC, Secure Boot, Windows Update ni cifrado. No hay limpieza de registro ni vaciado de RAM.

## 5. Comunicación frontend–backend

| Comando | Entrada | Efecto |
|---|---|---|
| `system_info`, `metrics`, `performance`, `connections`, `processes` | — | Solo lectura |
| `process_details`, `open_process_location` | PID y hora de inicio | Consulta firma y propiedades, o abre la carpeta |
| `end_process` | PID, hora de inicio, árbol | Finaliza; irreversible |
| `tune_process` | PID, hora de inicio, prioridad, afinidad | Reversible mientras el proceso siga abierto |
| `scan` | — | Vista previa; guarda el resultado en el backend y emite `scan-progress` |
| `scan_files` | análisis, regla, página | Lista de archivos |
| `clean` | análisis, selección, exclusiones, `dry_run` | Ejecuta o simula |
| `cancel` | — | Detiene análisis o limpieza |
| `list_startup`, `set_startup` | identificador, estado | Cambio reversible y verificado; UAC si hace falta |
| `list_apps`, `export_apps` | — | Inventario y CSV |
| `uninstall_apps` | número de lista y posiciones | Desinstalador oficial o gestor de paquetes; irreversible |
| `reinstall_app` | operación del historial | Vuelve a registrar el paquete o abre la Store |
| `app_leftovers`, `reveal_leftover` | — / posiciones | Solo informa de restos |
| `list_privacy`, `list_services`, `power_schemes`, `list_profiles` | — | Lectura |
| `apply_changes` | lista cerrada de cambios | Valida, captura, aplica (un UAC), verifica y registra |
| `save_profile`, `delete_profile` | perfil / identificador | Solo cambia `profiles.json` |
| `maintenance_status`, `disk_health`, `list_drivers`, `recurring_errors`, `update_history` | — | Lectura |
| `network_diagnosis` | — | Ping a la puerta de enlace y conexión al servidor de prueba de Windows |
| `flush_dns`, `battery_health` | — | `ipconfig /flushdns` y `powercfg`, sin elevar |
| `run_repair` | herramienta de una lista cerrada y unidad | UAC; consola propia; registra el código de salida |
| `launcher_config`, `save_launcher`, `set_start_with_windows`, `keyboard_config`, `save_keyboard` | configuración validada | Registra atajos y bandeja |
| `set_keymap` | pares de una lista de teclas | UAC; valor `Scancode Map`; reversible |
| `launcher_apps`, `launcher_icons`, `launcher_launch`, `save_layout`, `close_launcher` | identificadores del propio listado | Lo único que puede usar la ventana del lanzador (`capabilities/launcher.json`) |
| `storage_roots`, `analyze_storage` | número de ubicación | Árbol en memoria; emite `storage-progress` |
| `storage_folder`, `storage_list`, `find_duplicates` | análisis y números | Solo lectura |
| `recycle_items` | análisis, archivos, carpetas vacías | Envía a la papelera |
| `exclude_folder`, `exclusions`, `remove_exclusion` | carpeta del análisis | Exclusiones |
| `reveal_item`, `export_storage`, `open_windows_tool` | números o nombre fijo | Explorador, CSV en Descargas, herramientas de Windows |
| `history`, `revert` | identificador de operación | Restauración |
| `get_settings`, `save_settings` | ajustes validados | Preferencias |

## 6. Modelo de datos

SQLite, tabla `operations`: id, fecha, tipo, objetivo, detalle, archivos, bytes, omitidos, reversible, estado anterior (JSON), revertida. Los ajustes van en `settings.json`. Datos en `%LOCALAPPDATA%\Nitido2`, o en `data\` si hay un `portable.txt` junto al ejecutable (WebView2 guarda su caché aparte).

## 7. Restauración

- Ciclo de una operación: vista previa → validación → registro del estado anterior → ejecución → verificación → historial.
- Cambios de configuración: se guarda el valor exacto anterior y se restaura ese valor, o se elimina si no existía.
- Borrado de temporales y cachés y vaciado de papelera: **irreversibles**, y así se indica antes de confirmar.
- Cuarentena y puntos de restauración: previstos, antes de habilitar privacidad, servicios o desinstalación.

## 8. Plan y estado

| Fase | Contenido | Estado |
|---|---|---|
| 1 | Arquitectura, repositorio, interfaz base, IPC | Hecho |
| 2 | Panel y monitorización; gestor de procesos | Hecho, con los límites de la sección 10. SMART pasa a la fase 6 |
| 3 | Limpieza, almacenamiento, duplicados | Hecho, con los límites de la sección 11 |
| 4 | Arranque, aplicaciones, bloatware | Hecho salvo lo indicado en la sección 12 |
| 5 | Privacidad, servicios, perfiles | Hecho salvo lo indicado en la sección 13 |
| 6 | Mantenimiento y reparación | Hecho salvo lo indicado en la sección 14 |
| 7 | Personalización, lanzador, teclado | Hecho salvo lo indicado en la sección 15 |
| 8 | Distribución, CI, instalador, ARM64, documentación completa | Hecho salvo lo indicado en la sección 16 |

La interfaz solo muestra secciones que funcionan.

## 9. Criterios de aceptación

- Compila sin avisos (`clippy -D warnings`), `cargo fmt` limpio, pruebas de Rust y frontend en verde.
- Ningún borrado sin vista previa y confirmación; la simulación no modifica nada.
- Una unión, un archivo cambiado o en uso, y un archivo excluido no se borran (cubierto por pruebas).
- Un cambio de arranque se puede revertir al valor exacto anterior.
- Sin conexiones de red en funcionamiento normal.
- Cada función se declara hecha solo si se ha ejecutado y comprobado.

## 10. Monitorización: fuentes y límites

| Dato | Fuente |
|---|---|
| GPU: nombre, memoria, temperatura, frecuencias | D3DKMT (cualquier fabricante) |
| GPU: uso y memoria, total y por proceso | Contadores de rendimiento «GPU Engine» y «GPU … Memory» |
| Disco: lectura, escritura, tiempo activo, latencia | Contadores «PhysicalDisk» |
| Memoria comprometida y en caché | `GetPerformanceInfo` |
| Conexiones | `GetExtendedTcpTable` y `GetExtendedUdpTable` |

- **Red por proceso:** se muestran sus conexiones. Medir su velocidad exige administrador (ETW o EStats) y queda para cuando exista el auxiliar elevado.
- **«E/S» por proceso:** es toda su entrada y salida, no solo disco.
- **Temperatura de CPU:** Windows no tiene una API fiable; se indica como no disponible.
- Si el controlador no informa un valor (p. ej. temperatura en la gráfica integrada), se muestra «No disponible».

## 11. Almacenamiento y limpieza: decisiones y límites

- El análisis recorre carpetas sin seguir enlaces ni uniones. No lee la MFT, que exigiría administrador.
- Los archivos solo en la nube no cuentan como espacio y nunca se leen (leerlos los descargaría).
- Los tamaños son lógicos: los enlaces duros (frecuentes en WinSxS) se cuentan en cada nombre.
- Desde Almacenamiento solo se envían a la papelera archivos y carpetas vacías del usuario. Quedan fuera Windows, Program Files, ProgramData, AppData, `.dll`, `.sys`, bibliotecas de juegos, `node_modules` y `.git`.
- Antes de enviar se comprueba que el archivo no cambió. De un grupo de duplicados se conserva al menos una copia con el mismo SHA-256 en ese momento.
- Si un archivo no cabe en la papelera, Windows pregunta antes de destruirlo.
- Las dependencias de proyectos (`node_modules`, `target`, `.venv`, `vendor`) solo se informan.
- Lo que exige administrador (Windows Update, Optimización de entrega, Windows.old, registros y volcados) se delega en Almacenamiento de Windows y el Liberador de espacio, en lugar de borrarlo con código propio elevado.
- **Docker** no está implementado: no había Docker en el equipo de desarrollo para verificarlo.
- **Restos de programas desinstalados** pasa a la fase 4, porque necesita el inventario de aplicaciones.

## 12. Arranque, aplicaciones y bloatware: decisiones y límites

- **Arranque:** claves Run y RunOnce, carpetas, tareas de apps de la Store, tareas programadas fuera de `\Microsoft` y servicios ajenos a Windows.
- Un servicio «desactivado» pasa a inicio **manual**, no deshabilitado, para que lo que lo necesite pueda iniciarlo.
- Esencial/Opcional es una heurística por nombre, fabricante y ruta. Lo esencial (seguridad, audio, controladores, antitrampas) no se puede cambiar.
- **Impacto en el arranque:** no se muestra. Windows solo lo registra en un log que exige administrador.
- **Desinstalar:** programas clásicos con su desinstalador (MSI con `msiexec /x`), sin intérprete de órdenes; apps de la Store con `PackageManager` para el usuario actual. Protegidos: paquetes del sistema, frameworks, Store, instalador de aplicaciones y Seguridad de Windows.
- **Restos:** solo se detectan y muestran (nombre exacto, sin carpetas compartidas). Borrarlos, y limpiar entradas de registro huérfanas, **no está implementado**.
- **Bloatware:** solo lo que figura en `crates/core/rules/bloat.toml`; las herramientas de fabricante se marcan para conservar.
- **Sin implementar:** iconos, detección de programas poco usados y paquetes aprovisionados (para otros usuarios).
- **Sin verificar:** el cambio elevado (requiere aceptar UAC), el cambio real de tareas, servicios y apps de la Store, una desinstalación real y la reinstalación.

## 13. Privacidad, servicios y perfiles: decisiones y límites

- **Privacidad:** reglas en `crates/core/rules/privacy.toml`, incluidas en el ejecutable; solo nombran valores del registro. Las de equipo están limitadas a `HKLM\SOFTWARE\Policies\Microsoft`. Cada una indica su fuente, y dice cuándo el valor no está documentado por Microsoft.
- Desactivar un ajuste escribe el valor predeterminado (o borra el valor). «Revertir» en el historial devuelve exactamente lo que había.
- Las rutas y compatibilidades se han escrito sin consultar documentación en línea en esta sesión, y ningún ajuste se ha aplicado en una máquina de pruebas. Hay que comprobar su efecto en cada compilación.
- **Servicios:** se cambian los de terceros no protegidos y los de `rules/services.toml`. Defender, firewall y Windows Update no se pueden tocar.
- Las tareas programadas se gestionan desde Arranque.
- **Perfiles:** privacidad, servicios y plan de energía. Guardar, copiar (exportar) y pegar (importar).
- **Sin implementar:** borrar capturas de Recall, cerrar procesos en el perfil Gaming, entradas de arranque dentro de los perfiles y exportar el registro como `.reg`.
- **Elevación con otra cuenta:** los cambios de usuario no se elevan; los de arranque o servicios usan la cuenta administradora que acepte el UAC.
- **Sin verificar:** cualquier aplicación o reversión real, el UAC, Windows 10 y ARM64.

## 14. Mantenimiento: decisiones y límites

- **Herramientas:** SFC, DISM, `chkdsk /scan`, `defrag /O` y `SRSetRestorePoint`, con argumentos fijos. La unidad debe ser un volumen fijo que el proceso elevado vuelve a enumerar. La carpeta del sistema se pide a Windows, no a una variable de entorno.
- La salida se ve en una consola del proceso elevado; no se escribe ningún archivo desde él.
- **Discos:** `smart.rs` consulta cada disco con un manejador sin acceso de lectura ni escritura, así que no pide administrador ni puede modificar nada: SMART por `IOCTL_STORAGE_PREDICT_FAILURE` (SATA), registro de salud NVMe y temperatura. No lee los umbrales del fabricante: solo marca contadores de significado común (pendientes, irrecuperables, reasignados, cable, aparcamientos). Las unidades USB pueden no responder y salen «sin datos».
- **Batería:** informe de `powercfg`; solo aparece si hay batería. Su lectura solo está probada con un XML de ejemplo.
- **Red:** solo a petición; contacta `www.msftconnecttest.com`.
- **Sin implementar:** reparación propia de Windows Update (restablecer componentes), historial de rendimiento y lectura de volcados.
- **Sin verificar:** cualquier herramienta ejecutada con UAC, la creación del punto de restauración, el vaciado de DNS desde la interfaz, Windows 10 y ARM64.

## 15. Personalización, lanzador y teclado: decisiones y límites

- **Personalización:** `rules/personalize.toml`, mismo motor y reversión que privacidad. El menú contextual clásico y el botón de widgets no se tocan: exigen técnicas no documentadas o protegidas por Windows.
- **Atajos:** `RegisterHotKey`. No hay gancho de teclado: el programa solo recibe las combinaciones registradas. Las exclusiones sueltan los atajos según el ejecutable en primer plano.
- **Cambio de teclas:** `Scancode Map` de Windows. No permite dejar el equipo sin Ctrl, Alt o Supr, ni toca letras.
- **Lanzador:** aplicaciones de `shell:AppsFolder`, ventana propia en el monitor del puntero. Con lanzador o atajos activos, Nítido queda en la bandeja; apagados, cerrar la ventana termina el programa. Una sola instancia por sesión.
- **Sin implementar:** combinaciones que sustituyan a otras combinaciones de teclas, brillo, perfiles automáticos por aplicación, imagen de fondo propia y captura del atajo pulsando las teclas (se escribe).
- **Sin verificar:** pulsar un atajo real, abrir una app desde el lanzador, arrastrar, el menú de la bandeja, varios monitores, «Iniciar con Windows», aplicar un ajuste de apariencia y el cambio de teclas.

## 16. Seguridad, pruebas y distribución

**Revisión de la parte elevada.** Una restauración se valida igual que un cambio (nunca una entrada protegida ni un valor que el programa no pudo sustituir); Defender, firewall y actualizaciones quedan excluidos por nombre; no se escribe un mapa de teclas que impida Ctrl+Alt+Supr; las carpetas de Windows se piden a la API, no a variables de entorno.

**Pruebas.** Unidad e integración en Rust (incluidos fallo y cancelación a mitad de un borrado, restauraciones exactas y peticiones falsificadas), unidad en el frontend, `tests/e2e/smoke.ps1` (abre las 16 páginas) y `cargo audit` / `pnpm audit` sin avisos el 24-12-2026.

**Medidas** en un i7-4790K con Windows 11 26200: interfaz lista en 1 s, 0,06 % de CPU en reposo, 121 MB de memoria privada en 7 procesos (incluido WebView2), instalador de 3,6 MiB. Lecturas en frío: controladores 1,5 s, arranque 0,7 s, aplicaciones 0,5 s; el resto, menos de 0,4 s. Son valores de un solo equipo, no objetivos.

**Distribución.** `scripts/release.ps1` genera instalador NSIS por equipo, zip portable y `SHA256SUMS.txt`, sin rutas del equipo que compila. `Cargo.lock`, `pnpm-lock.yaml` y la versión de Rust de la CI fijan las entradas; no se ha comprobado que dos compilaciones sean idénticas byte a byte.

**Sin hacer:** firma de código, actualizador, aviso de versiones nuevas y pruebas del frontend sobre componentes.

**Fallo sin explicar:** en 2 de unas 40 aperturas automatizadas la interfaz no apareció en el árbol de accesibilidad a tiempo. No se reprodujo en 25 arranques seguidos; `smoke.ps1` vuelca ahora lo que ve si vuelve a ocurrir.

**Sin verificar:** el instalador (no se ha ejecutado), los flujos de GitHub Actions, la compilación ARM64, máquinas limpias, Windows 10 y otras ediciones, el UAC, y que las optimizaciones aplicadas no afecten a Windows Update, Defender, Store, Steam, Xbox, WSL, Docker, Hyper-V, VPN, Bluetooth, Wi-Fi, impresoras, audio, gráficos, suspensión e hibernación.

## Análisis inteligente

`src/lib/analysis.ts` convierte en recomendaciones las mismas lecturas que usan las demás páginas; es una función pura con pruebas. No calcula puntuaciones ni aplica cambios: cada recomendación enlaza a la página donde decidir. Umbrales: unidad al 90 % (importante con menos de 5 GB), memoria al 90 %, limpieza preseleccionada desde 200 MB, papelera desde 1 GB. La medida de limpieza usa `scan` con `keep = false`, para no invalidar la vista previa abierta en Limpieza. Una comprobación que falla se muestra como tal.

## Qué ha cambiado

`snapshot.rs` guarda en `reference.json` (carpeta de datos) el arranque, el tipo de inicio de los servicios de terceros y de los que tienen regla, y el estado de los ajustes de privacidad y personalización. Comparar solo lee. Un grupo que no se pudo leer en alguno de los dos lados se omite, para que un fallo de lectura no parezca una eliminación. La referencia solo se guarda cuando la persona lo pide.

## Avisos opcionales

Desactivados por defecto. Al activarlos el programa se queda en la bandeja y revisa, un minuto después y luego cada media hora, las unidades con menos del 10 % libre y los discos en riesgo (`alerts.rs`). Cada situación se avisa una vez, y otra si empeora o reaparece. Se usan las notificaciones de Windows, que exigen la clave `HKCU\Software\Classes\AppUserModelId\Nitido.App`; se crea al activar los avisos y se borra al desactivarlos. Desinstalar con los avisos activados deja esa clave.

## Windows Server 2025

Se admite con Experiencia de escritorio; Server Core no, porque la interfaz necesita WebView2. Se detecta por `InstallationType`. En un servidor no se ofrecen los ajustes de funciones que solo trae Windows 10/11, ni puntos de restauración (no existen), ni la regla del Registro remoto; el análisis no sugiere nada como prescindible y Arranque y Servicios avisan. La CI abre el programa en `windows-2025` y recorre todas las páginas. **No se ha probado en un servidor real con roles**, ni se han verificado allí los ajustes aplicados.
