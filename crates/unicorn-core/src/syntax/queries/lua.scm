; Lua. `function M.f()` y `function M:f()` usan la tabla como calificador.

(function_declaration name: (identifier) @name) @definition.function
(function_declaration
  name: (dot_index_expression table: (_) @scope field: (identifier) @name)) @definition.function
(function_declaration
  name: (method_index_expression table: (_) @scope method: (identifier) @name)) @definition.method

(chunk (variable_declaration) @header)
