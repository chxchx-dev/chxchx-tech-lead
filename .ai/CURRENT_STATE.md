# Current State

## Panel Git: errores con motivo y lecturas viejas (2026-12-02)

- **Errores sin detalle:** `features/git/problem.rs` solo leía stderr; git escribe «nothing to commit» en stdout, así que guardar archivos sin cambios daba «Git terminó con el código 1». Ahora lee ambas salidas, ignora `hint:`, prefiere líneas `fatal:`/`error:`/`remote:` (hasta 3) y distingue `NothingToCommit` («ya no tienen cambios por guardar… actualiza el panel»). Un tiempo agotado también lo dice.
- **Rama vieja tras crear/cambiar rama:** las lecturas del panel (refresco y sondeo) corren en hilos y podían llegar después del cambio, pisando el estado nuevo con el de la rama anterior. `Git.epoch` sube al empezar y terminar cada cambio y una lectura de una época anterior se descarta. El backend ya dejaba la rama nueva activa (prueba nueva).
- Verificado en Linux: fmt, 728 + 6 + 22 pruebas (un test de `self_update` falló una vez bajo carga y pasa solo; parece intermitente). **No visto en pantalla.**

## Renombrado a ChxStudio (2026-12-01)

- Comando único `chxstudio` (CLI/TUI; sin argumentos abre Studio), ventana `chxstudio-gui`, instalador visual `chxstudio-installer`; paquete Cargo y crate `chxstudio`. `chxchx-tech` y `chxchx` se retiraron. Assets: `chxstudio-*`.
- Compatibilidad: `data_home::resolve_default` mueve `~/.chxchx-tech-lead` a `~/.chxstudio` una vez (rename + enlace; en Windows sigue usando la vieja) y `data_home::env_home` acepta `CHXCHX_TECH_HOME`. `features/project_config_path.rs` resuelve `.ai/chxstudio.toml` o, si solo existe, `.ai/chxchx-tech.toml`. `install.sh` retira lanzadores, shims y entradas de menú con marca vieja.
- Se conservan a propósito: esquemas `chxchx.*`, `chxchx-agent-adapter` y su paquete Python, marcas `chxchx-tech:start/end` y `.chxchx-managed`, skills `chxchx-*`, `chxchx-protocol`/`chxchx-remote`, tema `chxchx`, la carpeta `ChxChxStudio/required-tools`, el repo `chxchx-dev/chxchx-tech-lead`, y en Windows `Programs\ChxChxStudio`, `Software\ChxChx\Studio` y la clave ARP.
- Verificado en Linux: fmt, clippy estricto, 723 + 6 + 22 pruebas, build `cli` y `packaging/tests` (40). **Sin verificar:** `install.ps1`, MSI, DMG y `release.yml` (no hay PowerShell ni CI aquí), y el actualizador in-app de versiones viejas (busca `chxchx-tech` en el paquete nuevo; migrar una vez con `install.sh --update`).

> Historial anterior: `.ai/history/CURRENT_STATE.md` (no se lee al iniciar un chat).

## Chats: límites de Claude y elecciones recordadas (2026-11-27)

- **Límites de Claude:** Claude Code emite `rate_limit_event` en `stream-json` con `unifiedWindows.five_hour` y `seven_day` (`utilization` 0..1, `resetsAt`). `integrations/agent_stream.rs::claude_rate_limits` lo convierte en un evento `limits` y la barra de uso muestra «quedan X% · reinicia en…» tras cada respuesta. El botón de Claude explica que se actualiza con el siguiente mensaje. Forma capturada de un evento real (Claude Code 2.1.327); `utilization` como fracción es una suposición razonable, sin contrastar con `/usage`.
- **Elecciones del chat:** modelo, esfuerzo, acceso (ahora **también acceso total**, a petición de la persona) y red se recuerdan por proyecto y agente (`ChatChoices`, `restore_choices`).
- **Rediseño y responsivo de Colmena** y comandos nuevos del chat (`/red`, `/acceso`, `/esfuerzo`, `/limites`, `/estado`) ya en `dev`.
- Verificado en Linux: fmt, clippy estricto, 715 + 6 + 22 pruebas y build `cli`. **No visto en pantalla** el porcentaje de Claude; Windows/macOS sin verificar.

## Basic Memory y Serena activos en cada arranque (2026-11-26)

- `features/mcp_auto.rs`: al iniciar o reiniciar, Studio comprueba en segundo plano (solo lectura de `~/.claude.json`) si Claude Code tiene `basic-memory` y `serena` para el proyecto; si falta alguno y el proyecto es de confianza y está preparado (`.ai/memory`), aplica la misma integración con copia y vuelta atrás que `integrate --client claude --apply` (CLI oficial). Idempotente y silenciosa si no hay nada que hacer. Solo Claude Code; Codex y OpenCode siguen con `integrate`. No visto en pantalla.
- Observación: `integrate --apply` devuelve «aplicó parcialmente» aunque todo salió bien, porque el aviso informativo del plan se cuenta como advertencia (`cli_view.rs`); pendiente de corregir.

## Colmena C3: búsqueda léxica de documentos (2026-11-26)

- `features/hive/rag.rs` + migración v3 (`rag_doc`, `rag_chunk` FTS5/BM25). Indexa `.md` y `.txt` que git no ignora (con `git ls-files`; fuera de git, un recorrido que salta `target`, `node_modules`, `.venv`), trocea por encabezados y bloques (sin cortar dentro de bloques de código), es incremental por SHA-256 y retira lo borrado. Nunca indexa `.env*`, `*credential*`, `*secret*`, claves ni certificados, y cada fragmento pasa por `error_cache::redact` antes de guardarse.
- CLI: `hive index` y `hive search "…" [--limit N] [--json]` (este último indexa antes lo que cambió).
- Medido (build debug, Linux): este repo 118 archivos/851 fragmentos en 5,1 s la primera vez y 0,14 s después; Vyro 71/472 en 2,2 s; unos 26 MB de memoria máxima.
- Verificado: fmt, clippy estricto, 703 + 36 + 6 + 22 pruebas y build `cli`. **Inyección en el chat hecha:** `hive/context.rs` añade hasta 4 fragmentos (≈2800 caracteres) citados al mensaje del agente cuando Colmena está activa; el índice se refresca en segundo plano al abrir el chat. **Pendiente de C3:** caja de búsqueda en el panel y verla en pantalla; indexar tarjetas, decisiones y diario.

## Colmena (extensión oficial, ADR 0018): C1, C2 y C2.5 hechas (2026-11-26)

- **Qué es:** extensión opt-in (Ajustes → Extensiones) con tablero, dependencias y decisiones por proyecto en SQLite (`rusqlite`, feature `hive`, en el build por defecto). Desactivada: sin icono, sin archivos y sin hilos. Una base por proyecto en `<datos>/hive/<clave>.db`; actualizar o reinstalar la app no la toca. Plan completo (local): `.ai/PLAN-COLMENA.md`; ADR 0018 (aceptado) y 0019 (propuesto, varias PC).
- **Hecho:** adapter `integrations/sqlite.rs` (WAL, migraciones numeradas, copia previa, rechazo de bases más nuevas); esquema v2 (fases, tarjetas, dependencias, decisiones, tarjeta↔decisión, eventos); `features/hive/board.rs` con las reglas (no avanzar con dependencias pendientes o decisiones abiertas, ciclos rechazados, terminar libera dependientes, decidir libera en cadena, una decisión no concede permisos); `chxstudio hive card|decision|import-vyro` (exige la extensión activa); importador de solo lectura de `.vyro/tasks.json` y `docs/DECISIONS.json` (idempotente; probado con Vyro real: 19 tarjetas, 22 dependencias, 10 decisiones).
- **Arreglo relacionado:** guardar `studio-preferences.json` conserva las claves que la versión en ejecución no conoce (dos ventanas o una versión vieja ya no borran la activación).
- **Verificado en Linux:** fmt, clippy estricto, 694 + 36 + 6 + 22 pruebas y build `cli`. **No verificado:** Windows/macOS, y el Kanban en columnas está implementado pero no visto en pantalla.
- **Panel de Studio (C2):** el panel de Colmena ya lista las decisiones que esperan a la persona (elegir opción o descartar) y las tarjetas por estado (crear, mover ◀ ▶); llama a `board.rs` fuera del hilo de la UI. Sin verificar visualmente aún; no es un Kanban de columnas (es una lista por estado en la barra lateral).
- **Siguiente:** vista Kanban ancha, dependencias/bloqueos desde la UI; C2.5 hecha vía `hive decision await` (empuje al chat pendiente); luego C3 (RAG léxico FTS5), C4, C5, C6 y C7.

## Nodo local, acceso remoto y app web: H0–H5 hechas (2026-11-21)

- **Qué existe** (todo en `dev`; ver [ROADMAP-HIBRIDO.md](ROADMAP-HIBRIDO.md) y [ADR 0017](adr/0017-local-node-and-remote-access.md)):
  - `crates/chxchx-protocol`: tipos del contrato (trabajos, eventos, respuestas, dispositivos, roles). Compila a WASM.
  - `features/jobs`: cola persistente (instantánea + diario), `JobRunner` con idempotencia, cancelación, tope de 50 en cola y respuestas a permisos; los turnos de agente corren como trabajos. `chxstudio jobs run|list|show`.
  - **Nodo** (feature `node`, ya en el build por defecto y en los paquetes de release desde 2026-11-21; el comando es opt-in, nada lo arranca solo): `node start|status|stop`, API v1 en `127.0.0.1`, eventos por WebSocket, `node pair|devices|revoke|audit`, `node remote status|enable|disable` con Tailscale. Presupuestos medidos: 10,4 MiB en reposo, 0 de CPU, `health` p95 1,13 ms.
  - **App web** (`apps/remote`, Dioxus/WASM, 610 KB comprimida) servida por el nodo en `/`: proyectos, chat en vivo con permisos y preguntas, trabajos, dispositivos y ajustes; instalable, sin red al arrancar y con reconexión. QR de vinculación en `node pair`.
- **Seguridad:** [NODE-SECURITY.md](NODE-SECURITY.md) (autorrevisión; riesgos aceptados y lo abierto).
- **Verificado:** Linux (18 + 509 + 6 + 22 pruebas, tres pasadas; clippy con `--features node`; builds por defecto y `cli`; WASM) y de punta a punta con Tailscale 1.104.7 real pasando por la tailnet desde la propia PC.
- **Cliente web:** 26 pasos de navegador en Chromium 139 (`apps/remote/e2e`); carga 0,89 s (4G típico) y 2,49 s (Slow 4G).
- **No verificado:** el cliente en Safari/iOS y Firefox, prueba desde otra red (celular con datos móviles), Windows (ACL del token y archivos) y macOS, Codex/OpenCode/Claude reales a través del nodo, CI remoto de los últimos pushes.
- **H5:** Studio delega turnos al nodo (opt-in en Ajustes → Nodo local, que también inicia/detiene el nodo y gestiona dispositivos) y `node service install|status|uninstall` lo instala como servicio de usuario (verificado en Linux; macOS y Windows sin verificar). El nodo guarda el error de arranque en `start.log` de su carpeta.
- **H6:** `manager status|plan|apply|update|watch|recover|keygen`: inventario, supervisión con backoff y corte, recuperación en lista cerrada, actualización firmada con vuelta atrás (solo Linux x86_64; clave pública publicada) y auto-ajuste de concurrencia. `v0.7.1` estable se publicó el 2026-11-22; su manifiesto contiene 12 assets con sus SHA-256 y la firma Ed25519 valida con la clave del repo. Hallazgo de compatibilidad: el actualizador incluido en `v0.6.3` requiere `asset.cli-wheel`/`sha256.cli-wheel`, retirados al pasar a `agent-adapter-wheel`, y por eso da «El manifiesto de Studio está incompleto» antes de cambiar archivos; la firma no es la causa. Hay que hacer esa migración una vez con `install.sh --update`. En las versiones nuevas, Studio solo consulta la etiqueta y abre la página; Windows/macOS usan instaladores. Ver HANDOFF.
- **Herramientas requeridas (PR #36, `vdev` → `dev`):** el instalador prepara un bundle por plataforma con Basic Memory `1.0.0`, Serena `2.1.0`, locks con hashes, wheels, `uv` y Python 3.12/3.13. `tools install --bundle` actualiza instalaciones anteriores sin red y conserva los intérpretes en datos de usuario. Se construyó el bundle Linux real y se verificó la instalación/actualización offline, incluidos shims viejos. Los instaladores de consola verifican el SHA; el instalador gráfico Linux/macOS y el MSI incluyen el bundle. Windows/macOS siguen pendientes del CI nativo y PowerShell no está disponible en esta máquina. Ver HANDOFF.
- **Siguiente:** probar con un teléfono real y completar la QA de Windows/macOS según [TEST-PENDIENTES.md](TEST-PENDIENTES.md); H7 queda fuera del plan.

## `old-version/` eliminada; empaquetado con el servicio de agentes (2026-11-19)

- **`old-version/` ya no existe** (CLI Python, sus 560 tests, `uv.lock`, scripts). Lo que seguía vivo se movió o se reemplazó: `install.sh`, `install.ps1` y `release_assets.py` están en `packaging/` con sus tests (39); el servicio `services/agent-adapter/` (50 tests) sustituye al *wheel* del CLI heredado; `chxstudio tools install` (Rust) sustituye a `chxstudio install` de Python (Basic Memory y Serena con `uv tool install`, con detección del `uv.exe` y la carpeta `tools` del MSI).
- Instaladores: **se retiró `--cli-only`** (`-CliOnly` en PowerShell) porque instalaba el CLI Python como comando; el paquete completo ya trae `chxstudio` y `chxchx`. El wheel del manifiesto pasa a `agent-adapter-wheel` (`chxchx_agent_adapter-*`), el binario instalado es `.venv/bin/chxchx-agent-adapter` y las variables de los launchers y shims, `CHXCHX_AGENT_ADAPTER`. La versión del release se lee de `Cargo.toml`.
- Windows: el lanzador `chxchx-python-helper` pasó a `chxchx-agent-adapter` (`python -m chxchx_agent_adapter`, feature `agent-adapter-launcher`); `build_windows_msi.ps1` empaqueta el wheel del servicio (sin dependencias de terceros), la acción del MSI `InstallRequiredTools` ejecuta `bin\chxstudio.exe tools install`, y `test_windows_msi.ps1` / `verify_windows_binaries.ps1` comprueban el nuevo lanzador. `release.yml` construye el wheel del servicio (`agent-adapter-wheel`), ya no compara versiones con un pyproject y ejecuta los tests de `packaging/`.
- Verificado en Linux: formato, Clippy estricto, `cargo test --locked` (376 unitarias, 6 catálogo, 22 flujos), `cargo check` de los builds `cli` y `agent-adapter-launcher`, `pytest` del servicio (50) y de `packaging/tests` (39: `install.sh` completo con `uv` y release falsos, manifiesto y generador del MSI). **No verificado: `install.ps1`, `build_windows_msi.ps1`, `test_windows_msi.ps1` ni el MSI (solo PowerShell en el runner de Windows), ni un release real con el servicio empaquetado, ni macOS.** `install.ps1` conserva ramas `$CliOnly` inalcanzables que conviene limpiar al probarlo en Windows.
- Siguiente: ejecutar `release.yml` a mano (`publish` desactivado) y revisar los artefactos y los instaladores en Windows y macOS; probar el servicio con Codex y OpenCode reales; QA nativa.

## Ruta heredada del chat retirada; qué falta para borrar `old-version/` (2026-11-19)

- Rust ya no usa el CLI Python para nada en tiempo de ejecución: se eliminó el protocolo heredado del chat (sondeo, lanzamiento y control de `chxstudio agent chat`), `find_cli`/`legacy_cli`/`supports_chat` y el plumbing `cli` de Studio. Claude corre desde Rust; Codex y OpenCode, desde `services/agent-adapter/`, y sin el servicio el chat dice cómo conseguirlo (`uv sync` en `services/agent-adapter` en un checkout, o `CHXCHX_AGENT_ADAPTER`). Los tests Studio de OpenCode usan un servicio falso. Verificado en Linux: formato, Clippy estricto y 371 unitarias estables en tres ejecuciones.
- **Lo que queda para poder borrar `old-version/`: empaquetado y release.** Decisiones del mantenedor: el actualizador solo avisa y abre la descarga (hecho), y el servicio viaja con su propio runtime. Hallazgos al intentarlo (no se tocó nada de esto, se revirtió un intento a medias):
  1. `old-version/scripts/install.sh` (687 líneas) e `install.ps1` (532) instalan el *wheel* del CLI Python en un `.venv` con `uv` y exportan `CHXSTUDIO_CLI`. Hay que cambiarlo por el wheel del servicio (`chxchx_agent_adapter-*`, binario `chxchx-agent-adapter`, variable `CHXCHX_AGENT_ADAPTER`, clave de manifiesto `agent-adapter-wheel`).
  2. El modo `--cli-only` de los instaladores instala **el CLI Python como comando `chxstudio`**; hay que reemplazarlo por los binarios Rust del paquete sin la app de escritorio.
  3. Los instaladores ejecutan `chxstudio install` (Python, `integrations/installers.py`) para instalar Basic Memory y Serena con `uv tool install`; ese comando se retiró del CLI, así que hace falta un equivalente Rust (por ejemplo `chxstudio tools install`) o que el instalador llame a `uv` directamente.
  4. `release_assets.py` toma la versión de `old-version/pyproject.toml` y empaqueta el *wheel* `cli-wheel`; la versión debe venir de `Cargo.toml`. `release.yml` compara versiones con el pyproject, construye el wheel en `old-version` y ejecuta los tests de instaladores allí.
  5. MSI de Windows: `scripts/build_windows_msi.ps1` empaqueta un runtime Python privado con el wheel heredado y `src/bin/chxchx-python-helper.rs` lo lanza (`python -c "from chxchx_tech_lead.cli import app"`); debe pasar a `python -m chxchx_agent_adapter` como `chxchx-agent-adapter.exe` (el adapter Rust ya busca ese nombre junto al binario). Afecta también a `generate_windows_msi_wxs.py`, `test_windows_msi.ps1`, `verify_windows_binaries.ps1`, `build.rs` y `Cargo.toml`.
  6. `src/interfaces/installer.rs` incrusta `old-version/scripts/install.sh` con `include_str!`.
  Los scripts y sus tests (`old-version/tests/installers`) deben moverse a `packaging/`. Los instaladores de Linux/macOS se pueden probar con `pytest`; los de Windows (PowerShell/MSI) solo se verifican en el runner de Windows, así que conviene hacerlo con CI a mano.
- Después: borrar `old-version/` (y su `uv.lock`, tests y `.venv`), actualizar README/MANUAL y `.gitignore`.

## Actualizador de Studio en Rust: avisa y abre la descarga (2026-11-19)

- `integrations/studio_update.rs` ya no usa el CLI Python: lee el último release por la redirección de `github.com/chxchx-dev/chxchx-tech-lead/releases/latest` con el `curl` del sistema (solo HTTPS, 15 s, sin token ni API), compara versiones (un prerelease es anterior a su release) y abre la página del release con el abridor del sistema (`xdg-open`, `open`, `rundll32`); solo abre páginas de los releases del proyecto. Studio muestra "Hay una versión nueva · Ver la descarga". No reemplaza binarios: se instala con los instaladores del release. Comprobado contra GitHub real (devuelve `v0.6.3`).
- Verificado en Linux: formato, Clippy estricto y `cargo test --locked` (381 unitarias, 6 catálogo, 21 flujos).
- Con esto el CLI Python ya solo lo usa la ruta heredada del chat (Codex/OpenCode sin servicio). Siguiente: empaquetar el servicio con su runtime en el release, retirar esa ruta y las piezas de `old-version/` del flujo de release.

## Comandos centrales portados y heredados retirados (2026-11-19)

- Portados a Rust: `projects switch ALIAS [--dry-run]` (suspende los workspaces activos de los demás proyectos registrados, activa el destino con su trust y recuerda `last_project` con backup del registro; comprueba el trust del destino antes de suspender nada) y `workspace errors [PATH] [--limit N]` / `workspace report-error` (registro acotado a 200 entradas en `cache/errors.jsonl`, con recorte y redacción de secretos —corregida una fuga del original con `Authorization: Bearer <token>`—, escritura atómica y sin seguir enlaces). Los fallos de `workspace start/resume` y `projects switch` quedan registrados.
- Retirados (ya no se delegan al CLI Python; dicen dónde vive ahora la función): `run`/`attach`/`stop` → `workspace start|stop` o Studio; `ci`, `deploy` → sin reemplazo; `editor` → Studio; `bridge` → contrato interno del Studio anterior; `install`/`setup` → `init . --apply` o el instalador visual; `sync` → `projects sync`; `skill`/`pack`/`mod` → plurales; `workspace attach|terminal|open` → terminales del Studio (no hay Zellij); `workspace status|handoff`, `projects prepare`; `agent add|start|attach|preflight|list|status|chat|chat-handoff` → Studio/TUI (`agent chat-state` sigue).
- Verificado en Linux: formato, Clippy estricto, `cargo test --locked` (378 unitarias, 6 catálogo, 21 flujos) y los builds `cli` y `cli tui` sin avisos. Sin CI remota de este cambio.
- Quedan dos usos del CLI Python: el actualizador de Studio (`bridge studio-update`, atado al formato de release actual: manifiesto, paquetes y wheel del CLI) y la ruta heredada del chat para Codex/OpenCode cuando no se encuentra el servicio. Ambos se retiran con el rediseño del release (paso 4 del plan anterior), que necesita decidir cómo se actualiza el producto.

## Estado actual

- Producto: paquete Rust único con CLI, TUI y Studio Iced; `old-version/` conserva el ayudante Python, instaladores y actualización puenteados mientras se completa el port. La autoridad de las funciones nuevas está en Rust.
- Distribución Windows: se mantiene ZIP/`install.ps1` y se añadió el MSI per-user, aún pendiente de pasar por una release remota antes de estar disponible a usuarios.
- La suite de release publica los canales `stable` y `dev` con un manifiesto común. El CI remoto no se verificó en este checkout.
- Los límites de paridad del Studio y los portes pendientes permanecen en `.ai/EDITOR-PARITY.md` y `.ai/ROADMAP.md`.
