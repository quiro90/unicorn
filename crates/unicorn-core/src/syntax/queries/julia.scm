; Julia. También la forma corta `f(x) = …` en el nivel superior o de un módulo.

(module_definition name: (identifier) @name) @definition.module
(function_definition (signature (call_expression . (identifier) @name))) @definition.function
(function_definition (signature (typed_expression (call_expression . (identifier) @name)))) @definition.function
(function_definition (signature (where_expression (call_expression . (identifier) @name)))) @definition.function
(macro_definition (signature (call_expression . (identifier) @name))) @definition.macro
(struct_definition (type_head . (identifier) @name)) @definition.struct
(struct_definition (type_head (binary_expression . (identifier) @name))) @definition.struct
(abstract_definition (type_head . (identifier) @name)) @definition.type
(source_file (assignment . (call_expression . (identifier) @name)) @definition.function)
(module_definition (assignment . (call_expression . (identifier) @name)) @definition.function)

(using_statement) @header
(import_statement) @header
