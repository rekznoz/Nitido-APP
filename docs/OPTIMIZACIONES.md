# Catálogo de optimizaciones

Generado por `scripts/gen-docs.py` a partir de `crates/core/rules`. No editar a mano.

## Limpieza

Borrado definitivo, con vista previa y confirmación.

| Regla | Qué borra | Antigüedad mínima | Fuente |
| --- | --- | --- | --- |
| Temporales del usuario | Archivos de más de un día en tu carpeta Temp. | 24 h | https://learn.microsoft.com/windows/win32/fileio/creating-and-using-a-temporary-file |
| Temporales de Windows | Archivos de más de un día en Windows\Temp. | 24 h | https://learn.microsoft.com/windows-server/administration/windows-commands/cleanmgr |
| Volcados de memoria | Minivolcados de pantallazos azules de más de 14 días. | 336 h | https://learn.microsoft.com/troubleshoot/windows-server/performance/memory-dump-file-options |
| Descargas de Windows Update | Paquetes de más de 10 días. | 240 h | https://learn.microsoft.com/troubleshoot/windows-client/installing-updates-features-roles/additional-resources-for-windows-update |
| Informes de errores y volcados | De más de 7 días. Consérvalos si investigas un fallo. | 168 h | https://learn.microsoft.com/windows/win32/wer/wer-settings |
| Caché de miniaturas e iconos | El Explorador la vuelve a crear. Los archivos en uso se omiten. | 0 h | https://learn.microsoft.com/windows/win32/shell/thumbnail-providers |
| Caché de shaders (DirectX, NVIDIA, AMD, Intel) | Se regenera, pero los juegos pueden tartamudear la primera vez. | 0 h | https://learn.microsoft.com/windows/win32/direct3d12/shader-cache |
| Caché de Microsoft Edge | No toca contraseñas, historial, cookies ni marcadores. | 0 h | https://chromium.googlesource.com/chromium/src/+/main/docs/user_data_dir.md |
| Caché de Google Chrome | No toca contraseñas, historial, cookies ni marcadores. | 0 h | https://chromium.googlesource.com/chromium/src/+/main/docs/user_data_dir.md |
| Caché de Brave | No toca contraseñas, historial, cookies ni marcadores. | 0 h | https://chromium.googlesource.com/chromium/src/+/main/docs/user_data_dir.md |
| Caché de Opera | No toca contraseñas, historial, cookies ni marcadores. | 0 h | https://help.opera.com/en/latest/web-preferences/ |
| Caché de Firefox | Solo la carpeta cache2 de cada perfil. | 0 h | https://support.mozilla.org/kb/profiles-where-firefox-stores-user-data |
| Caché de Discord | Imágenes y código en caché; se vuelven a descargar. | 0 h | https://www.electronjs.org/docs/latest/api/app#appgetpathname |
| Caché de npm | Paquetes descargados; npm los vuelve a bajar. | 0 h | https://docs.npmjs.com/cli/commands/npm-cache |
| Caché de pip | Paquetes descargados; pip los vuelve a bajar. | 0 h | https://pip.pypa.io/en/stable/topics/caching/ |
| Caché de Cargo | Solo los .crate descargados. | 0 h | https://doc.rust-lang.org/cargo/guide/cargo-home.html |
| Caché HTTP de NuGet | Respuestas descargadas; no toca la carpeta de paquetes instalados. | 0 h | https://learn.microsoft.com/nuget/consume-packages/managing-the-global-packages-and-cache-folders |
| Caché de Microsoft Teams | Solo la caché web; no toca la sesión ni los chats. | 0 h | https://learn.microsoft.com/troubleshoot/microsoftteams/teams-administration/clear-teams-cache |
| Caché de Slack | Imágenes y código en caché; se vuelven a descargar. | 0 h | https://www.electronjs.org/docs/latest/api/app#appgetpathname |
| Caché de Microsoft Store | Archivos en caché de la tienda; se vuelven a descargar. | 0 h | https://learn.microsoft.com/windows-server/administration/windows-commands/wsreset |
| Restos de instaladores (Squirrel) | Temporales que dejan las actualizaciones de Discord, Slack y similares. | 0 h | https://github.com/Squirrel/Squirrel.Windows/blob/develop/docs/using/install-process.md |
| Caché de Yarn | Paquetes descargados; Yarn los vuelve a bajar. | 0 h | https://yarnpkg.com/cli/cache/clean |
| Caché de metadatos de pnpm | Solo los metadatos; no toca el almacén de paquetes (usa «pnpm store prune»). | 0 h | https://pnpm.io/cli/store |
| Caché de Bun | Paquetes descargados; Bun los vuelve a bajar. | 0 h | https://bun.sh/docs/install/cache |
| Caché de Composer | Paquetes descargados; Composer los vuelve a bajar. | 0 h | https://getcomposer.org/doc/06-config.md#cache-dir |


## Privacidad

Reversible desde el historial, que guarda el valor anterior.

### Datos de diagnóstico opcionales

Limita el envío a los datos obligatorios.

- Consecuencias: Los datos obligatorios se siguen enviando. Configuración mostrará que lo gestiona la organización.
- Riesgo: low
- Cambia: `HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection` → `AllowTelemetry` = `1`
- Fuente: Directiva documentada: System/AllowTelemetry.

### Personalización basada en diagnósticos

Evita que los diagnósticos se usen para sugerencias y anuncios.

- Consecuencias: Menos sugerencias personalizadas.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\Privacy` → `TailoredExperiencesWithDiagnosticDataEnabled` = `0`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Identificador publicitario

Impide que las apps usen tu identificador para anuncios.

- Consecuencias: Seguirá habiendo anuncios, menos personalizados.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo` → `Enabled` = `0`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Informes de errores

Deja de enviar informes de fallos de tu usuario.

- Consecuencias: Microsoft y los fabricantes no recibirán tus fallos.
- Riesgo: medium
- Cambia: `HKCU\Software\Microsoft\Windows\Windows Error Reporting` → `Disabled` = `1`
- Fuente: Directiva documentada: ErrorReporting/DisableWindowsErrorReporting.

### Solicitudes de comentarios

Windows deja de pedirte opinión.

- Consecuencias: Ninguna.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Siuf\Rules` → `NumberOfSIUFInPeriod` = `0`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Historial de actividad

No publica ni sube tu actividad.

- Consecuencias: Sin historial de actividad entre equipos.
- Riesgo: low
- Cambia: `HKLM\SOFTWARE\Policies\Microsoft\Windows\System` → `PublishUserActivities` = `0`; `HKLM\SOFTWARE\Policies\Microsoft\Windows\System` → `UploadUserActivities` = `0`
- Fuente: Directiva documentada: Privacy/PublishUserActivities.

### Seguimiento de apps abiertas

Windows no registra qué apps abres.

- Consecuencias: El menú Inicio no mostrará las más usadas.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced` → `Start_TrackProgs` = `0`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Sugerencias del menú Inicio

Quita recomendaciones de apps y consejos en Inicio.

- Consecuencias: Ninguna.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager` → `SystemPaneSuggestionsEnabled` = `0`; `HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager` → `SubscribedContent-338388Enabled` = `0`; `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced` → `Start_IrisRecommendations` = `0`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Anuncios en la pantalla de bloqueo

Quita consejos y promociones de la pantalla de bloqueo.

- Consecuencias: Ninguna.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager` → `RotatingLockScreenOverlayEnabled` = `0`; `HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager` → `SubscribedContent-338387Enabled` = `0`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Contenido promocional en Configuración

Quita sugerencias dentro de Configuración.

- Consecuencias: Ninguna.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager` → `SubscribedContent-338393Enabled` = `0`; `HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager` → `SubscribedContent-353694Enabled` = `0`; `HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager` → `SubscribedContent-353696Enabled` = `0`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Apps promocionadas

Windows no instala ni sugiere apps patrocinadas.

- Consecuencias: Ninguna. No desinstala las que ya estén.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager` → `SilentInstalledAppsEnabled` = `0`; `HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager` → `PreInstalledAppsEnabled` = `0`; `HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager` → `OemPreInstalledAppsEnabled` = `0`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Resultados web en la búsqueda

La búsqueda de Windows deja de consultar Bing.

- Consecuencias: Sin resultados web. Algunas compilaciones recientes ignoran este valor.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\Search` → `BingSearchEnabled` = `0`; `HKCU\Software\Microsoft\Windows\CurrentVersion\SearchSettings` → `IsDynamicSearchBoxEnabled` = `0`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Historial de búsqueda local

No guarda lo que buscas en este equipo.

- Consecuencias: Menos sugerencias al buscar.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\SearchSettings` → `IsDeviceSearchHistoryEnabled` = `0`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Widgets

Desactiva el panel de widgets y sus noticias.

- Consecuencias: El botón y el panel desaparecen.
- Riesgo: low
- Cambia: `HKLM\SOFTWARE\Policies\Microsoft\Dsh` → `AllowNewsAndInterests` = `0`
- Fuente: Directiva documentada: NewsAndInterests/AllowNewsAndInterests.

### Noticias e intereses

Quita las noticias de la barra de tareas de Windows 10.

- Consecuencias: Sin el botón del tiempo y noticias.
- Riesgo: low
- Cambia: `HKLM\SOFTWARE\Policies\Microsoft\Windows\Windows Feeds` → `EnableFeeds` = `0`
- Fuente: Directiva documentada: Directiva Windows Feeds.

### Sugerencias de búsqueda de Edge

Edge no envía lo que escribes para sugerir.

- Consecuencias: Sin sugerencias en línea. Edge dirá que lo gestiona la organización.
- Riesgo: low
- Cambia: `HKLM\SOFTWARE\Policies\Microsoft\Edge` → `SearchSuggestEnabled` = `0`
- Fuente: Directiva documentada: Microsoft Edge SearchSuggestEnabled.

### Diagnósticos de Edge

Edge no envía datos de diagnóstico.

- Consecuencias: Edge dirá que lo gestiona la organización.
- Riesgo: low
- Cambia: `HKLM\SOFTWARE\Policies\Microsoft\Edge` → `DiagnosticData` = `0`
- Fuente: Directiva documentada: Microsoft Edge DiagnosticData.

### Personalización de escritura

No recopila palabras para mejorar el diccionario.

- Consecuencias: Menos predicciones personalizadas.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\InputPersonalization` → `RestrictImplicitTextCollection` = `1`; `HKCU\Software\Microsoft\InputPersonalization` → `RestrictImplicitInkCollection` = `1`; `HKCU\Software\Microsoft\Input\TIPC` → `Enabled` = `0`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Reconocimiento de voz en línea

La voz no se envía a Microsoft.

- Consecuencias: El dictado en línea deja de funcionar.
- Riesgo: medium
- Cambia: `HKCU\Software\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy` → `HasAccepted` = `0`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Acceso a la ubicación

Deniega el acceso de las apps a la ubicación para tu usuario.

- Consecuencias: Las apps que necesiten la ubicación dejarán de funcionar con ello, incluidas videollamadas y mapas.
- Riesgo: medium
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\location` → `Value` = `Deny`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Acceso a la cámara

Deniega el acceso de las apps a la cámara para tu usuario.

- Consecuencias: Las apps que necesiten la cámara dejarán de funcionar con ello, incluidas videollamadas y mapas.
- Riesgo: medium
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam` → `Value` = `Deny`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Acceso a el micrófono

Deniega el acceso de las apps a el micrófono para tu usuario.

- Consecuencias: Las apps que necesiten el micrófono dejarán de funcionar con ello, incluidas videollamadas y mapas.
- Riesgo: medium
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone` → `Value` = `Deny`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Acceso a los contactos

Deniega el acceso de las apps a los contactos para tu usuario.

- Consecuencias: Las apps que necesiten los contactos dejarán de funcionar con ello, incluidas videollamadas y mapas.
- Riesgo: medium
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\contacts` → `Value` = `Deny`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Acceso a el calendario

Deniega el acceso de las apps a el calendario para tu usuario.

- Consecuencias: Las apps que necesiten el calendario dejarán de funcionar con ello, incluidas videollamadas y mapas.
- Riesgo: medium
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\appointments` → `Value` = `Deny`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Apps en segundo plano

Las apps de la Store no se ejecutan en segundo plano.

- Consecuencias: Pueden llegar tarde correos y notificaciones.
- Riesgo: medium
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications` → `GlobalUserDisabled` = `1`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Sincronización de configuración

No sube tus ajustes a tu cuenta.

- Consecuencias: Tus otros equipos no recibirán estos ajustes.
- Riesgo: medium
- Cambia: `HKLM\SOFTWARE\Policies\Microsoft\Windows\SettingSync` → `DisableSettingSync` = `2`; `HKLM\SOFTWARE\Policies\Microsoft\Windows\SettingSync` → `DisableSettingSyncUserOverride` = `1`
- Fuente: Directiva documentada: Sync Your Settings.

### Windows Spotlight

La pantalla de bloqueo no descarga imágenes de Microsoft.

- Consecuencias: Elige después una imagen fija en Configuración.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager` → `RotatingLockScreenEnabled` = `0`
- Fuente: Valor que escribe la aplicación Configuración; Microsoft no lo documenta.

### Copilot

Aplica la directiva de desactivación.

- Consecuencias: Las versiones recientes de Copilot son una app: quítala en Bloatware.
- Riesgo: low
- Cambia: `HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot` → `TurnOffWindowsCopilot` = `1`
- Fuente: Directiva documentada: WindowsAI/TurnOffWindowsCopilot (obsoleta).

### Capturas de Recall

Impide guardar capturas de pantalla para Recall.

- Consecuencias: Recall no funcionará. Las capturas existentes se borran desde Configuración.
- Riesgo: low
- Cambia: `HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsAI` → `DisableAIDataAnalysis` = `1`
- Fuente: Directiva documentada: WindowsAI/DisableAIDataAnalysis.

### Click to Do

Desactiva el análisis de pantalla para acciones con IA.

- Consecuencias: Sin Click to Do.
- Riesgo: low
- Cambia: `HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsAI` → `DisableClickToDo` = `1`
- Fuente: Directiva documentada: WindowsAI/DisableClickToDo.


## Personalización

Reversible desde el historial, que guarda el valor anterior.

### Tema de Windows

Usa el tema oscuro en aplicaciones y en Windows.

- Consecuencias: Apagado deja el tema claro.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize` → `AppsUseLightTheme` = `0`; `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize` → `SystemUsesLightTheme` = `0`
- Fuente: Valor que escribe la aplicación Configuración o el Explorador; Microsoft no lo documenta.

### Transparencias

Fondos opacos en la barra de tareas y los menús.

- Consecuencias: Menos efectos visuales.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize` → `EnableTransparency` = `0`
- Fuente: Valor que escribe la aplicación Configuración o el Explorador; Microsoft no lo documenta.

### Animaciones de la barra de tareas

La barra de tareas cambia sin animación.

- Consecuencias: El resto de animaciones se ajusta en Accesibilidad.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced` → `TaskbarAnimations` = `0`
- Fuente: Valor que escribe la aplicación Configuración o el Explorador; Microsoft no lo documenta.

### Alineación de la barra de tareas

Coloca Inicio a la izquierda.

- Consecuencias: Ninguna.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced` → `TaskbarAl` = `0`
- Fuente: Valor que escribe la aplicación Configuración o el Explorador; Microsoft no lo documenta.

### Botón Vista de tareas

Quita el botón de la barra de tareas.

- Consecuencias: Win+Tab sigue funcionando.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced` → `ShowTaskViewButton` = `0`
- Fuente: Valor que escribe la aplicación Configuración o el Explorador; Microsoft no lo documenta.

### Búsqueda en la barra de tareas

Quita el cuadro de búsqueda de la barra de tareas.

- Consecuencias: Se puede buscar escribiendo en Inicio.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\Search` → `SearchboxTaskbarMode` = `0`
- Fuente: Valor que escribe la aplicación Configuración o el Explorador; Microsoft no lo documenta.

### Segundos en el reloj

Muestra los segundos.

- Consecuencias: Actualiza el reloj cada segundo.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced` → `ShowSecondsInSystemClock` = `1`
- Fuente: Valor que escribe la aplicación Configuración o el Explorador; Microsoft no lo documenta.

### Opción «Finalizar tarea» en la barra

Añade «Finalizar tarea» al menú de cada icono.

- Consecuencias: Cerrar así puede perder trabajo sin guardar.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings` → `TaskbarEndTask` = `1`
- Fuente: Valor que escribe la aplicación Configuración o el Explorador; Microsoft no lo documenta.

### Extensiones de archivo

El Explorador muestra .exe, .pdf…

- Consecuencias: Ayuda a reconocer archivos engañosos.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced` → `HideFileExt` = `0`
- Fuente: Valor que escribe la aplicación Configuración o el Explorador; Microsoft no lo documenta.

### Archivos ocultos

El Explorador muestra los ocultos.

- Consecuencias: No muestra los protegidos del sistema.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced` → `Hidden` = `1`
- Fuente: Valor que escribe la aplicación Configuración o el Explorador; Microsoft no lo documenta.

### El Explorador se abre en

El Explorador empieza en las unidades.

- Consecuencias: Ninguna.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced` → `LaunchTo` = `1`
- Fuente: Valor que escribe la aplicación Configuración o el Explorador; Microsoft no lo documenta.

### Espaciado del Explorador

Menos espacio entre elementos.

- Consecuencias: Menos cómodo al tacto.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced` → `UseCompactMode` = `1`
- Fuente: Valor que escribe la aplicación Configuración o el Explorador; Microsoft no lo documenta.

### Avisos de «termina de configurar»

Quita las pantallas que ofrecen servicios tras actualizar.

- Consecuencias: Ninguna.
- Riesgo: low
- Cambia: `HKCU\Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement` → `ScoobeSystemSettingEnabled` = `0`
- Fuente: Valor que escribe la aplicación Configuración o el Explorador; Microsoft no lo documenta.


## Servicios de Windows que se pueden pasar a otro tipo de inicio

| Servicio | Para qué sirve | Sugerido | Consecuencias |
| --- | --- | --- | --- |
| DiagTrack | Telemetría (Experiencias del usuario conectado). | manual | Se envían menos diagnósticos; algunas funciones de comentarios lo vuelven a iniciar. |
| MapsBroker | Gestor de mapas descargados. | manual | Los mapas sin conexión no se actualizan solos. |
| RetailDemo | Modo de demostración de tienda. | disabled | Ninguna en un equipo personal. |
| Fax | Servicio de fax. | disabled | No podrás enviar faxes. |
| RemoteRegistry | Permite cambiar el registro desde otro equipo. | disabled | Algunas herramientas de administración remota lo necesitan. |


## Perfiles

| Perfil | Para qué | Cambios |
| --- | --- | --- |
| Seguro | Publicidad y comentarios; no cambia funciones del sistema. | 6 |
| Equilibrado | Publicidad, contenido promocional y apps en segundo plano. | 11 |
| Privacidad | Reduce los datos opcionales y la personalización en línea. | 18 |
| Gaming | Plan de alto rendimiento y sin sugerencias. No toca Xbox, Steam ni controladores. | 5 |
| Desarrollo | Publicidad fuera; conserva WSL, Docker, Hyper-V y la virtualización. | 7 |
| Portátil | Plan de ahorro de energía y menos actividad en segundo plano. | 5 |
| Avanzado | Todo lo anterior de privacidad, permisos de ubicación y servicios opcionales. Lee cada línea. | 28 |


## Aplicaciones prescindibles

Solo se proponen; desinstalar no es reversible.

| Coincidencia | Perfil | Motivo |
| --- | --- | --- |
| Microsoft.BingNews | conservative | Noticias y contenido promocional. |
| Microsoft.BingSports | conservative | Deportes de MSN. |
| Microsoft.BingWeather | balanced | El Tiempo de MSN, con anuncios. |
| Microsoft.MicrosoftSolitaireCollection | conservative | Juegos de cartas con anuncios y suscripción. |
| king.com. | conservative | Juegos promocionados (Candy Crush y similares). |
| Microsoft.MicrosoftOfficeHub | conservative | Portada promocional de Microsoft 365. No son las aplicaciones de Office. |
| Microsoft.Getstarted | conservative | Consejos de Windows. |
| Microsoft.WindowsFeedbackHub | balanced | Envío de comentarios a Microsoft. |
| Microsoft.GetHelp | advanced | Ayuda de Windows. Algunos solucionadores de problemas la abren. |
| Clipchamp.Clipchamp | balanced | Editor de vídeo de Microsoft. Se puede reinstalar desde la Store. |
| Microsoft.People | balanced | Contactos antiguos de Windows. |
| MicrosoftTeams | balanced | Chat personal de Teams. No es el Teams del trabajo. |
| Microsoft.SkypeApp | balanced | Skype. |
| Microsoft.YourPhone | advanced | Enlace Móvil. Quítalo solo si no conectas el teléfono al PC. |
| Microsoft.MixedReality.Portal | balanced | Solo sirve con visores de realidad mixta. |
| Microsoft.Microsoft3DViewer | balanced | Visor de modelos 3D. |
| Microsoft.ZuneVideo | advanced | Películas y TV: es el reproductor de vídeo de muchos equipos. |
| SpotifyAB.SpotifyMusic | advanced | A menudo viene preinstalado; quítalo solo si no lo usas. |
| Microsoft.Copilot | balanced | Asistente de inteligencia artificial de Microsoft. |
| Microsoft.XboxGamingOverlay | advanced | Barra de juego (Win+G). Algunos juegos muestran avisos si falta. |
| Microsoft.XboxSpeechToTextOverlay | advanced | Subtítulos de chat de Xbox. Solo si no usas Xbox ni Game Pass. |
| Microsoft.GamingApp | advanced | Aplicación Xbox: necesaria para Game Pass. |
| WildTangent | conservative | Juegos de prueba preinstalados por fabricantes. |
| McAfee | advanced | Suele venir como prueba. Al quitarlo, comprueba que Microsoft Defender se vuelve a activar. |
| ExpressVPN | advanced | A menudo preinstalado como promoción. Quítalo solo si no lo usas. |
| Microsoft OneDrive | advanced | Usa su desinstalador oficial. Antes descarga los archivos que estén solo en la nube. |


## Utilidades que conviene conservar

| Coincidencia | Motivo |
| --- | --- |
| Armoury Crate | Perfiles térmicos, ventiladores e iluminación ASUS. |
| MyASUS | Gestión de batería y controladores ASUS. |
| Lenovo Vantage | Batería, teclas especiales y firmware Lenovo. |
| OMEN Gaming Hub | Perfiles térmicos HP. |
| Dell Power Manager | Gestión térmica y de batería Dell. |
| MSI Center | Ventiladores e iluminación MSI. |
| MSI Afterburner | Control de la tarjeta gráfica. |
| NVIDIA | Controlador gráfico y sus componentes. |
| AMD Software | Controlador gráfico AMD. |
| Realtek | Controlador de audio o red. |
| Logitech G HUB | Configuración de tus periféricos. |
