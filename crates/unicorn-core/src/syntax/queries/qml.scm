; QML. Cada objeto es una definición con el nombre de su tipo; dentro, funciones, propiedades
; y señales.

(ui_object_definition type_name: (_) @name) @definition.object
(function_declaration name: (identifier) @name) @definition.function
(ui_property name: (identifier) @name) @definition.property
(ui_signal name: (identifier) @name) @definition.property
(ui_inline_component name: (identifier) @name) @definition.class

(ui_import) @header
(ui_pragma) @header
