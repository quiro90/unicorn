# Detección de agentes y perfiles

Explore confirmado. Se autorizó implementar las tres mejoras propuestas para OpenCode, las rutas de entorno de Copilot, Gemini y Qwen, y los perfiles de MiniMax. Se conserva la selección existente de Claude y Codex.

Continuidad: `extend`, compatibilidad `required` para la selección de agentes, las ubicaciones existentes de skills y hooks y el registro de instalación.

Estado: done. Las pruebas dirigidas del Manager pasaron en Windows con dependencias locales. La interfaz pasó `npm run check` (0 errores, 0 advertencias) y `npm run build`.

| Paso | Depende de | Estado |
|---|---|---|
| [Detección e integración](01-manager.md) | — | done |

Cierre verificado y archivo autorizado por el usuario. La documentación vigente está en [Instalador](../../docs/instalador.md). La suite completa de Go no se ejecutó.
