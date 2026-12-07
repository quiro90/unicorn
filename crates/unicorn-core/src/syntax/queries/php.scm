; PHP. El HTML alrededor no cuenta. `namespace X;` (sin llaves) es cabecera.

(namespace_definition name: (_) @name body: (_)) @definition.namespace
(class_declaration name: (name) @name) @definition.class
(interface_declaration name: (name) @name) @definition.interface
(trait_declaration name: (name) @name) @definition.trait
(enum_declaration name: (name) @name) @definition.enum
(function_definition name: (name) @name) @definition.function
(method_declaration name: (name) @name) @definition.method

((method_declaration name: (name) @_n) @test (#match? @_n "^test"))

(namespace_definition !body) @header
(namespace_use_declaration) @header
(const_declaration) @header
(expression_statement (require_once_expression)) @header
(expression_statement (require_expression)) @header
(expression_statement (include_expression)) @header
(expression_statement (include_once_expression)) @header
