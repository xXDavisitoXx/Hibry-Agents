# Hybrid-Agents

Oficina virtual para dirigir agentes de IA desde el navegador. El servidor Rust integra la interfaz compilada, SQLite y HTTPS. La primera versión incluye proyectos por usuario, un despacho reservado para el CEO, edición de la oficina, tareas con dependencias y agentes estáticos o autónomos.

## Arranque

Con Rust y Cargo instalados, ejecuta `cargo run --locked` desde la raíz del repositorio. Abre https://127.0.0.1:8443 y usa el código de alta que muestra la terminal para crear el primer administrador. El certificado es autofirmado. Verifica su huella SHA-256 con la que aparece en la consola.

Si tenías abierta una versión anterior, detén ese proceso y vuelve a ejecutar el comando. El servidor incorpora los archivos web al compilar. Recargar el navegador solo actualiza la página que entrega el proceso en ejecución.

## Desarrollo de la interfaz

| Archivo fuente | Función |
| --- | --- |
| [frontend/app.ts](frontend/app.ts) | Sesión, proyectos, perfiles, editor, tareas y comunicación con Rust |
| [frontend/office.ts](frontend/office.ts) | Escenario, personajes, animación y rutas en Canvas |
| [frontend/types.ts](frontend/types.ts) | Tipos de datos y operaciones de la API |
| [web/index.html](web/index.html) y [web/style.css](web/style.css) | Estructura y estilos |

Edita los módulos TypeScript en `frontend/`. Con Node.js y npm instalados, ejecuta `npm install` y luego `npm run build` para regenerar los módulos JavaScript de `web/`. El [tsconfig.json](tsconfig.json) activa el modo estricto. Vuelve a ejecutar `cargo run --locked` para incorporar los cambios. Los archivos compilados se incluyen en el repositorio para que el servidor pueda compilarse sin Node.js.

## Modelos y datos

- llama.cpp en `127.0.0.1:8080/v1`. Los agentes iniciales usan `Qwen3.5-9B-Q5_K_M`. Elige otro modelo al editar el perfil.
- Ollama en `127.0.0.1:11434/api`. Las claves locales opcionales se leen de `HYBRID_LLAMA_KEY` y `HYBRID_OLLAMA_KEY`.
- API compatible con Chat Completions mediante `HYBRID_API_URL` (base HTTPS que incluye el prefijo de versión) y `HYBRID_API_KEY`. Al elegirla se envían las instrucciones y la entrega anterior seleccionada al servicio externo.
- La cola procesa una petición a la vez. El límite es de salida por tarea. La pausa impide iniciar la siguiente. La cancelación puede dejar trabajo ya procesado por el proveedor.
- `HYBRID_DATA` permite seleccionar un directorio privado para datos, certificado y clave. En Unix debe tener permisos 700. Las tareas y resultados se guardan en SQLite sin cifrado de aplicación.
- Para recuperar el acceso local usa `cargo run --locked -- --localhost`. El puerto local predeterminado es 8443 y se puede cambiar con `HYBRID_LOCAL_PORT` en el primer arranque o con esa opción.

El [plan inicial](docs/PLAN.md) recoge también funciones futuras. Los presupuestos acumulados, el acceso a archivos y la ejecución de comandos por agentes están fuera de esta versión.
