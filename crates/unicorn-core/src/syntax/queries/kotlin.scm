; Kotlin. `interface` y `enum class` también son `class_declaration`; el `companion object`
; sin nombre no agrega nivel (sus funciones quedan en la clase).

(class_declaration "interface" name: (identifier) @name) @definition.interface
(class_declaration name: (identifier) @name) @definition.class
(object_declaration name: (identifier) @name) @definition.object
(companion_object name: (identifier) @name) @definition.object
(function_declaration name: (identifier) @name) @definition.function
(secondary_constructor "constructor" @name) @definition.constructor
(class_body (property_declaration (variable_declaration (identifier) @name)) @definition.property)
(type_alias type: (identifier) @name) @definition.type

(package_header) @header
(import) @header
(source_file (property_declaration) @header)
