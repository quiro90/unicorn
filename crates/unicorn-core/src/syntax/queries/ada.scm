; Ada. Paquetes (especificación y cuerpo) agrupan subprogramas.

(package_declaration name: (_) @name) @definition.package
(package_body name: (_) @name) @definition.package
(subprogram_body [(function_specification name: (_) @name) (procedure_specification name: (_) @name)]) @definition.function
(subprogram_declaration [(function_specification name: (_) @name) (procedure_specification name: (_) @name)]) @definition.function
(full_type_declaration . (identifier) @name) @definition.type

(with_clause) @header
(use_clause) @header
