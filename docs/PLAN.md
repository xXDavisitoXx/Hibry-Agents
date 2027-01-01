# Plan de Hybrid-Agents

Propuesta para revisión previa a la implementación.

## Primera experiencia completa

1. Ejecutar Hybrid-Agents y abrir la dirección HTTPS local que muestra en la consola. Crear la cuenta de administración mediante el asistente de primer inicio.
2. Crear un proyecto, elegir si permite enviar datos a la nube y configurar una conexión a un modelo. Poder explorar y editar la oficina sin configurar ningún proveedor.
3. Colocar dos escritorios. Crear una analista y un revisor, elegir su aspecto, darles instrucciones y asignar a cada uno un modelo. Ambos empiezan en modo estático.
4. Asignar un informe a la analista desde su menú contextual. Preparar una revisión que dependa del informe y activar el modo autónomo del revisor con un presupuesto.
5. Iniciar el informe manualmente. Cuando esté listo, el revisor recibirá el resultado autorizado y realizará la revisión. El tablero mostrará las dos entregas, su procedencia y el uso de cada modelo.
6. Volver a abrir el proyecto tras reiniciar. Se conservarán la oficina y el trabajo realizado. Una operación interrumpida cuyo resultado se desconozca requerirá revisión antes de repetirla.

Esta experiencia combina la representación de actividad y el editor de [Pixel Agents](https://github.com/pixel-agents-hq/pixel-agents#features) con las tareas, colaboración y memoria de [Agent Office](https://github.com/harishkotra/agent-office#-what-can-it-do). Se propone crear gráficos y código propios.

## Arquitectura

| Componente | Diseño propuesto | Responsabilidad |
| --- | --- | --- |
| Servidor | Rust, Tokio y Axum | HTTPS, identidad, permisos, API y entrega de recursos web incluidos en el ejecutable. |
| Orquestador | Módulos Rust independientes del transporte | Validar transiciones de tareas, asignar trabajo, reservar presupuesto, cancelar y registrar resultados. |
| Datos | SQLite con migraciones y claves externas | Guardar usuarios, miembros de proyecto, agentes, escenarios, tareas, dependencias, ejecuciones, consumo y eventos. |
| Conectores | Interfaz común en Rust | Traducir solicitudes, respuestas, uso y errores según el proveedor. Aplicar tiempos de espera y límites de tamaño. |
| Navegador | Módulos JavaScript, HTML, CSS y Canvas 2D | Dibujar la oficina, editarla y mostrar formularios, tablero, resultados y permisos. Sin Node.js en ejecución. |

El servidor será la autoridad sobre el estado. Las acciones usarán HTTP con JSON y los cambios llegarán al navegador mediante [Server-Sent Events](https://developer.mozilla.org/en-US/docs/Web/API/Server-sent_events/Using_server-sent_events). Un identificador por evento permitirá recuperar cambios tras una desconexión o recargar el estado si el historial ha caducado. Las ediciones concurrentes comprobarán la versión del escenario antes de guardar.

### Oficina y controles

- Vista 2D con cuadrícula, zoom y desplazamiento. Editar suelos, paredes y mobiliario, mover, rotar, borrar y deshacer. Validar posiciones y guardar por proyecto.
- Crear, duplicar, personalizar y archivar personajes. Separar el número de personajes visibles del máximo de inferencias simultáneas. Conservar el historial de los agentes archivados.
- Clic derecho, pulsación larga o botón accesible por teclado para abrir el mismo menú. Ofrecer asignar tarea, iniciar, cancelar, alternar modo, editar perfil, consultar consumo y ver historial.
- Estados visibles con texto e icono para disponible, en cola, trabajando, esperando aprobación, bloqueado y error. El tablero también permitirá operar sin usar el lienzo.
- Fondo en caché, redibujado al cambiar la escena y animación limitada a los elementos activos. Suspender el dibujo con la pestaña oculta. La navegación del personaje se calcula en el cliente y nunca invoca un modelo.

### Autonomía y consumo

| Situación | Estático | Autónomo |
| --- | --- | --- |
| Sin trabajo | Cero llamadas | Cero llamadas |
| Tarea asignada y lista | Espera una orden de inicio | Puede empezar si tiene permisos y presupuesto |
| Dependencia pendiente | Espera | Espera el evento de finalización |
| Límite agotado o aprobación pendiente | Se bloquea | Se bloquea |

El cambio a estático impedirá nuevos pasos automáticos. La opción de cancelar intentará detener además la solicitud en curso. El proveedor podría facturar la parte ya procesada. Habrá una pausa general de proyecto.

El orquestador comprobará dependencias sin ciclos, permisos, cupos de concurrencia y límites de pasos, tiempo y tokens por tarea, agente y proyecto. Antes de llamar al modelo reservará presupuesto en una transacción. Al finalizar conciliará el uso que comunique el proveedor. Las cifras estimadas se marcarán como tales. Si no puede garantizarse un límite estricto, se bloqueará la ejecución autónoma que lo requiera.

Registrar cada intento con un identificador único. Evitar ejecuciones duplicadas por doble clic, reconexión o reinicio. Limitar los reintentos y la profundidad de delegación. Los mensajes de los agentes no activarán conversaciones indefinidas. La memoria inicial incluirá instrucciones, notas y entregas seleccionadas del proyecto con un máximo de contexto.

## Proveedores y privacidad

Cada conexión tendrá un protocolo, una URL base autorizada, una referencia a credenciales y una lista de modelos permitidos. Cada agente elegirá una conexión y un modelo. El equipo podrá cambiar de proveedor sin rediseñar el escenario. La inferencia local se delegará inicialmente a servidores externos instalados por el usuario.

| Orden propuesto | Integración | Cómo validarla |
| --- | --- | --- |
| 1 | [Ollama nativo](https://docs.ollama.com/api/chat) y [Chat Completions de OpenAI](https://platform.openai.com/docs/api-reference/chat/create) con URL configurable | Probar un flujo de texto completo, errores, límites, cancelación y datos de consumo. |
| 2 | llama.cpp, LM Studio, vLLM, SGLang, MLX mediante servidor, Jan, KoboldCpp y Text Generation WebUI | Evaluar cada servidor y versión con el adaptador compatible. Añadir adaptadores específicos donde sean necesarios. |
| 3 | Anthropic, Google Gemini y OpenAI Responses | Incorporar las API nativas y sus funciones específicas. |
| 4 | xAI, Mistral, DeepSeek, Alibaba Qwen y Zhipu | Validar por proveedor la autenticación, los modelos, las capacidades y las diferencias de protocolo. |

El orden está abierto a revisión. Se publicará una matriz por combinación probada con versión, texto, respuesta progresiva, herramientas, salida estructurada y métricas de uso. La compatibilidad parcial de un protocolo, como documenta [Ollama](https://docs.ollama.com/api/openai-compatibility), exige verificar cada función. Los conectores de terminal para agentes ya instalados tendrían permisos propios y un ciclo de ejecución distinto.

Los proyectos locales solo admitirán conexiones locales autorizadas. No habrá cambio automático a la nube por fallo. Antes de compartir datos se mostrará el destino y el contexto incluido. Un proceso local que reenvíe datos a terceros requiere controles de red adicionales para garantizar aislamiento.

## Seguridad desde el primer arranque

- **Rust**. Aplicar `#![forbid(unsafe_code)]` y la política `unsafe_code = "forbid"` en todos los paquetes propios, incluidas pruebas y scripts de compilación. Verificarlo en integración continua. Las dependencias externas pueden contener código `unsafe` y se revisarán por separado. Véase la [documentación del compilador](https://doc.rust-lang.org/rustc/lints/listing/allowed-by-default.html#unsafe-code).
- **Inicio**. Escuchar en `127.0.0.1` de forma predeterminada. El asistente local exigirá un código aleatorio de un solo uso mostrado en consola. Crear el primer administrador y deshabilitar el alta inicial en una única transacción. Nunca habilitar el asistente en una interfaz remota.
- **HTTPS**. Generar con rcgen un certificado autofirmado para localhost y las direcciones de bucle local al arrancar por primera vez. Usar rustls, proteger la clave con permisos del sistema y reutilizar el certificado mientras sea válido. Mostrar su huella y prever renovación. [El navegador puede avisar hasta que se configure la confianza](https://letsencrypt.org/docs/certificates-for-localhost/). Admitir certificados propios para red local.
- **Ajustes**. Solo administración podrá crear o desactivar usuarios, gestionar proveedores y modificar dirección o puerto. Validar los nombres o IP de acceso frente al certificado, advertir al ampliar la exposición y aplicar los cambios al reiniciar. Ofrecer un arranque de recuperación limitado a localhost.
- **Acceso**. Guardar contraseñas mediante [Argon2id con sal individual](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html). Limitar intentos y verificaciones simultáneas. Usar [sesiones revocables](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html) con caducidad y cookies Secure, HttpOnly y SameSite. Validar origen, Host y protección CSRF. Comprobar pertenencia y rol de proyecto en cada operación y flujo de eventos.
- **Secretos y salidas**. Resolver credenciales en el servidor mediante el almacén del sistema o secretos proporcionados al proceso. Excluirlas del cliente, los registros y las exportaciones. Validar destinos, restringir redirecciones y verificar TLS remoto. Renderizar resultados como texto sin ejecutar HTML ni instrucciones incrustadas. Aplicar una política de seguridad de contenido restrictiva.
- **Herramientas**. La propuesta inicial limita el trabajo a tareas y resultados dentro de la aplicación. El acceso a carpetas, escritura o ejecución de procesos requiere definir permisos, aislamiento y aprobación por acción antes de habilitarlo. El modelo nunca podrá concederse permisos.

## Entregas y pruebas de aceptación

| Fase | Entrega | Criterio para darla por terminada |
| --- | --- | --- |
| 1 | Ejecutable, HTTPS, SQLite, asistente, inicio de sesión, usuarios y ajustes de red | Dos altas simultáneas solo crean un administrador inicial. El certificado se conserva tras reiniciar. Un usuario ordinario no puede cambiar la escucha. |
| 2 | Proyectos, miembros, oficina editable, personajes y menú contextual | Editar y recargar conserva el diseño. Dos proyectos no comparten datos sin autorización. Abrir la oficina funciona sin modelos. |
| 3 | Conexiones y tareas manuales | Ejecutar una tarea local y otra mediante una API configurada. Simular respuestas lentas, credenciales erróneas y caídas sin filtrar secretos ni duplicar solicitudes. |
| 4 | Colaboración, tablero en vivo, presupuestos y autonomía | Completar el ejemplo de la analista y el revisor. Verificar que dos ejecuciones concurrentes no superan la reserva y que la pausa bloquea el siguiente paso. |
| 5 | Distribución y pruebas multiplataforma | Compilar y probar en Linux, macOS y Windows. Comprobar migraciones, recuperación, controles de teclado y funcionamiento sin servicios de nube. |

Desde la primera fase se ejecutarán formato, Clippy, pruebas y revisión de dependencias. Se medirán por separado CPU y memoria del servidor, navegador y motor de inferencia. Registrar el equipo y las versiones para comparar reposo y actividad con 1, 10 y 50 personajes. En una prueba de diez minutos sin tareas, el contador de solicitudes a modelos debe permanecer en cero, incluso con todos los agentes en modo autónomo.

## Decisiones antes de programar

1. Confirmar si el primer alcance incluye acceso a archivos o ejecución de comandos. Esto condiciona el aislamiento y las pruebas de la primera entrega.
2. Elegir los conectores que se probarán primero y si se necesitan agentes de terminal desde el principio.
3. Decidir si la siguiente entrega abarca la base segura de la fase 1 o el recorrido completo de las fases 1 a 4.
