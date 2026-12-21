; F#. `module X` al principio del archivo es el espacio de nombres (no agrega nivel); un
; `module X =` interno sí. Las funciones son `let` con argumentos.

(type_definition (anon_type_defn (type_name type_name: (identifier) @name))) @definition.class
(type_definition (interface_type_defn (type_name type_name: (identifier) @name))) @definition.interface
(type_definition (record_type_defn (type_name type_name: (identifier) @name))) @definition.record
(type_definition (union_type_defn (type_name type_name: (identifier) @name))) @definition.type
(type_definition (enum_type_defn (type_name type_name: (identifier) @name))) @definition.enum
(type_definition (type_abbrev_defn (type_name type_name: (identifier) @name))) @definition.type
(type_definition (type_extension (type_name type_name: (identifier) @name))) @definition.extension
(member_defn (method_or_prop_defn name: (property_or_ident method: (identifier) @name))) @definition.method
(member_defn (method_or_prop_defn name: (property_or_ident (identifier) @name .))) @definition.method
(declaration_expression
  (function_or_value_defn (function_declaration_left . (identifier) @name))) @definition.function
(module_defn . (identifier) @name) @definition.module

(import_decl) @header
