; HLSL: funciones y structs como en C++, más `cbuffer`.

(function_definition
  declarator: (function_declarator declarator: [(identifier) @name (field_identifier) @name])) @definition.function
(struct_specifier name: (type_identifier) @name body: (_)) @definition.struct
(class_specifier name: (type_identifier) @name body: (_)) @definition.class
(namespace_definition name: (_) @name body: (_)) @definition.namespace

(preproc_include) @header
(preproc_def) @header
(declaration) @header
