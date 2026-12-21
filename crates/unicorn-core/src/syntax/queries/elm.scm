; Elm. La anotación de tipos se suma al inicio de la función.

(value_declaration (function_declaration_left . (lower_case_identifier) @name)) @definition.function
(type_alias_declaration name: (upper_case_identifier) @name) @definition.type
(type_declaration name: (upper_case_identifier) @name) @definition.type
(port_annotation name: (lower_case_identifier) @name) @definition.function

(module_declaration) @header
(import_clause) @header
