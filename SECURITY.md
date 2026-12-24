# Política de seguridad

## Avisar de una vulnerabilidad

No abras una incidencia pública. Usa «Report a vulnerability» en la pestaña *Security* del repositorio de GitHub. Indica versión, pasos para reproducirla y qué permite hacer.

Solo se corrige la última versión publicada.

## Modelo

- La aplicación corre sin privilegios. Cada cambio que necesita administrador lanza una copia del mismo ejecutable con una sola petición de una lista cerrada, que vuelve a validar.
- Cualquier programa del usuario puede pedir esa misma operación, pero Windows muestra el aviso de UAC. No aceptes uno que no hayas provocado.
- Instalada, la aplicación está en Archivos de programa. En modo portable, el ejecutable está en una carpeta que otros programas tuyos pueden modificar: podrían sustituirlo antes de que aceptes el UAC.
- El ejecutable y el instalador **no están firmados**. Comprueba el SHA-256 publicado; Windows SmartScreen mostrará un aviso.
- La interfaz no carga contenido remoto, tiene una CSP estricta y cada ventana solo puede usar los comandos que necesita.

## Fuera de alcance

Un atacante que ya tiene permisos de administrador o control de la sesión del usuario.
