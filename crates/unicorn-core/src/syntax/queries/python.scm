; Python. Un decorador envuelve a la definición (la regla genérica deja una sola). Tests de
; pytest/unittest: `test_*` y clases `Test*`.

(decorated_definition definition: (function_definition name: (identifier) @name)) @definition.function
(decorated_definition definition: (class_definition name: (identifier) @name)) @definition.class
(function_definition name: (identifier) @name) @definition.function
(class_definition name: (identifier) @name) @definition.class

((function_definition name: (identifier) @_n) @test (#match? @_n "^test_?"))
((decorated_definition definition: (function_definition name: (identifier) @_n)) @test (#match? @_n "^test_?"))
((class_definition name: (identifier) @_n) @test (#match? @_n "^Test"))

(import_statement) @header
(import_from_statement) @header
(future_import_statement) @header
(module (expression_statement (assignment)) @header)
