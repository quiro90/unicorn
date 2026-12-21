; Swift. `class`, `struct`, `enum`, `extension` y `actor` comparten nodo; los distingue la palabra clave.

(class_declaration declaration_kind: "class" name: (_) @name) @definition.class
(class_declaration declaration_kind: "struct" name: (_) @name) @definition.struct
(class_declaration declaration_kind: "enum" name: (_) @name) @definition.enum
(class_declaration declaration_kind: "extension" name: (_) @name) @definition.extension
(class_declaration declaration_kind: "actor" name: (_) @name) @definition.actor
(protocol_declaration name: (_) @name) @definition.protocol
(function_declaration name: (simple_identifier) @name) @definition.function
(protocol_function_declaration name: (simple_identifier) @name) @definition.method
(init_declaration "init" @name) @definition.constructor
(typealias_declaration name: (_) @name) @definition.type

((function_declaration name: (simple_identifier) @_n) @test (#match? @_n "^test"))

(import_declaration) @header
(source_file (property_declaration) @header)
