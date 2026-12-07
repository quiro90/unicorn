; GLSL: funciones y structs como en C.

(function_definition
  declarator: (function_declarator declarator: (identifier) @name)) @definition.function
(declaration
  declarator: (function_declarator declarator: (identifier) @name)) @definition.function
(struct_specifier name: (type_identifier) @name body: (_)) @definition.struct

(preproc_call) @header
(preproc_include) @header
(preproc_def) @header
(declaration) @header
