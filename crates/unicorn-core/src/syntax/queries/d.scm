; D. `this(…)` es el constructor; `unittest { … }` es un test.

(class_declaration (identifier) @name) @definition.class
(struct_declaration (identifier) @name) @definition.struct
(interface_declaration (identifier) @name) @definition.interface
(union_declaration (identifier) @name) @definition.union
(enum_declaration (identifier) @name) @definition.enum
(template_declaration (identifier) @name) @definition.type
(function_declaration (identifier) @name) @definition.function
(constructor (this) @name) @definition.constructor
((unittest_declaration (unittest) @name) @definition.function @test)

(module_declaration) @header
(import_declaration) @header
