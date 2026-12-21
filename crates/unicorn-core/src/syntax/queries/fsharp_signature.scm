; F#, archivos de firma (`.fsi`).

(value_definition (value_declaration_left (identifier_pattern (long_identifier_or_op (identifier) @name)))) @definition.function
(type_definition (_ (type_name type_name: (identifier) @name))) @definition.type
(module_defn . (identifier) @name) @definition.module

(import_decl) @header
