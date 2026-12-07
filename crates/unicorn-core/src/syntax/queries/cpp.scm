; C++. Como C, más clases, namespaces, métodos dentro y fuera de la clase (`A::f`, con `A`
; como calificador) y plantillas: la definición es el `template_declaration` entero.

(template_declaration
  [(function_definition
     declarator: [
       (function_declarator declarator: [
         (identifier) @name (field_identifier) @name (operator_name) @name
         (qualified_identifier scope: (_) @scope name: (_) @name)])
       (pointer_declarator declarator: (function_declarator declarator: [
         (identifier) @name (field_identifier) @name
         (qualified_identifier scope: (_) @scope name: (_) @name)]))
       (reference_declarator (function_declarator declarator: [
         (identifier) @name (field_identifier) @name (operator_name) @name
         (qualified_identifier scope: (_) @scope name: (_) @name)]))
     ])
   (declaration declarator: (function_declarator declarator: [(identifier) @name (field_identifier) @name]))]) @definition.function
(template_declaration (class_specifier name: (type_identifier) @name)) @definition.class
(template_declaration (struct_specifier name: (type_identifier) @name)) @definition.struct

(function_definition
  declarator: [
    (function_declarator declarator: [
      (identifier) @name (field_identifier) @name (destructor_name) @name (operator_name) @name
      (qualified_identifier scope: (_) @scope name: (_) @name)])
    (pointer_declarator declarator: (function_declarator declarator: [
      (identifier) @name (field_identifier) @name (operator_name) @name
      (qualified_identifier scope: (_) @scope name: (_) @name)]))
    (pointer_declarator declarator: (pointer_declarator declarator: (function_declarator declarator: [
      (identifier) @name (field_identifier) @name
      (qualified_identifier scope: (_) @scope name: (_) @name)])))
    (reference_declarator (function_declarator declarator: [
      (identifier) @name (field_identifier) @name (operator_name) @name
      (qualified_identifier scope: (_) @scope name: (_) @name)]))
  ]) @definition.function

; declaraciones de funciones y métodos (prototipos, miembros de la clase)
(declaration
  declarator: [
    (function_declarator declarator: [(identifier) @name (destructor_name) @name (operator_name) @name])
    (pointer_declarator declarator: (function_declarator declarator: (identifier) @name))
    (reference_declarator (function_declarator declarator: (identifier) @name))
  ]) @definition.function
(field_declaration
  declarator: [
    (function_declarator declarator: [(field_identifier) @name (operator_name) @name])
    (pointer_declarator declarator: (function_declarator declarator: (field_identifier) @name))
    (reference_declarator (function_declarator declarator: (field_identifier) @name))
  ]) @definition.function

(class_specifier name: (type_identifier) @name body: (_)) @definition.class
(struct_specifier name: (type_identifier) @name body: (_)) @definition.struct
(union_specifier name: (type_identifier) @name body: (_)) @definition.union
(enum_specifier name: (type_identifier) @name body: (_)) @definition.enum
(namespace_definition name: (_) @name body: (_)) @definition.namespace
(type_definition declarator: (type_identifier) @name) @definition.type
(alias_declaration name: (type_identifier) @name) @definition.type
(concept_definition name: (identifier) @name) @definition.type
(preproc_function_def name: (identifier) @name) @definition.macro

; Google Test: `TEST(Suite, Caso) { ... }`
((function_definition
   declarator: (function_declarator declarator: (identifier) @_m)) @test
 (#match? @_m "^(TEST|TEST_F|TEST_P|TYPED_TEST|TYPED_TEST_P|BENCHMARK)$"))

(preproc_include) @header
(preproc_def) @header
(using_declaration) @header
(alias_declaration) @header
(declaration) @header
