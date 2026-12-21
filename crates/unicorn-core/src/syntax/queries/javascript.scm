; JavaScript. `export …` envuelve a la definición (la regla genérica deja una sola); las
; funciones como valor (`const f = () => …`) cuentan solo en el nivel superior.

(export_statement declaration: (class_declaration name: (_) @name)) @definition.class
(export_statement declaration: (function_declaration name: (_) @name)) @definition.function
(export_statement declaration: (generator_function_declaration name: (_) @name)) @definition.function
(export_statement
  declaration: (lexical_declaration
    (variable_declarator name: (identifier) @name
      value: [(arrow_function) (function_expression) (generator_function)]))) @definition.function

(class_declaration name: (_) @name) @definition.class
(function_declaration name: (_) @name) @definition.function
(generator_function_declaration name: (_) @name) @definition.function
(method_definition name: (_) @name) @definition.method
(program
  (lexical_declaration
    (variable_declarator name: (identifier) @name
      value: [(arrow_function) (function_expression) (generator_function)])) @definition.function)
(program
  (variable_declaration
    (variable_declarator name: (identifier) @name
      value: [(arrow_function) (function_expression) (generator_function)])) @definition.function)

(import_statement) @header
(program (lexical_declaration) @header)
(program (variable_declaration) @header)
(program (expression_statement (call_expression function: (identifier) @_r (#eq? @_r "require"))) @header)
