; Fortran (forma libre y fija). Módulos y programas agrupan sus procedimientos.

(module (module_statement (name) @name)) @definition.module
(program (program_statement (name) @name)) @definition.program
(function (function_statement name: (name) @name)) @definition.function
(subroutine (subroutine_statement name: (name) @name)) @definition.function
(derived_type_definition (derived_type_statement (type_name) @name)) @definition.type
(interface (interface_statement (name) @name)) @definition.interface

(use_statement) @header
