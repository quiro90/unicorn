# Detección e integración

Verificar las carpetas que usa el instalador para OpenCode, Copilot, Gemini y Qwen. Descubrir directorios de datos MiniMax identificables y respetar su variable de entorno. Ofrecer la skill de usuario por perfil, con selección validada en el plan, reinstalación y desinstalación mediante el registro existente. Cubrir falsos positivos, rutas alternativas y selección con pruebas en carpetas temporales. Actualizar bindings, ventana y documentación.

- [x] Detección y destinos de instalación. Pasaron `TestClientTargets` y `TestDetectEffectiveClientDirectory`.
- [x] Selección de MiniMax, rechazo de una ruta ajena, instalación, reaplicación y desinstalación. Pasó `TestMiniMaxProfileSelection`.
- [x] Selector, resumen, bindings y documentación del instalador actualizados.

Docs: `.litespec/docs/instalador.md` recoge la raíz efectiva de los agentes y la detección de perfiles MiniMax mediante `config.yaml`.
