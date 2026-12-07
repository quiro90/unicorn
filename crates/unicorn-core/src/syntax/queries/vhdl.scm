; VHDL.

(entity_declaration entity: (_) @name) @definition.module
(architecture_definition architecture: (_) @name) @definition.module
(package_declaration package: (_) @name) @definition.package
(package_definition package: (_) @name) @definition.package
(subprogram_definition (function_specification function: (_) @name)) @definition.function
(subprogram_definition (procedure_specification procedure: (_) @name)) @definition.function
(component_declaration component: (_) @name) @definition.type

(library_clause) @header
(use_clause) @header
