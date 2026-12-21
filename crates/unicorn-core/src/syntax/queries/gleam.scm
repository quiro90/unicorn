; Gleam.

(function name: (identifier) @name) @definition.function
(type_definition (type_name name: (type_identifier) @name)) @definition.type
(type_alias (type_name name: (type_identifier) @name)) @definition.type
(external_function name: (identifier) @name) @definition.function

(import) @header
(constant) @header
