; Dart. El miembro de una clase es el `member_declaration` entero (incluye sus anotaciones);
; su nombre es el último identificador de la firma (`Canvas.fromJson` → `fromJson`).

(class_declaration name: (identifier) @name) @definition.class
(mixin_declaration name: (identifier) @name) @definition.mixin
(extension_declaration name: (identifier) @name) @definition.extension
(extension_declaration !name "extension" @name) @definition.extension
(extension_type_declaration name: (extension_type_name) @name) @definition.class
(enum_declaration name: (identifier) @name) @definition.enum

(function_declaration
  signature: (function_signature name: (identifier) @name)) @definition.function

; constructores con nombre (`Canvas.empty`) antes que los simples: gana el primer patrón
(member_declaration
  [(declaration
     [(constructor_signature (identifier) "." (identifier) @name)
      (constant_constructor_signature (identifier) "." (identifier) @name)
      (redirecting_factory_constructor_signature (identifier) "." (identifier) @name)])
   (method_declaration
     (method_signature
       [(factory_constructor_signature (identifier) "." (identifier) @name)
        (redirecting_factory_constructor_signature (identifier) "." (identifier) @name)]))]) @definition.constructor
(member_declaration
  [(declaration
     [(constructor_signature . (identifier) @name)
      (constant_constructor_signature . (identifier) @name)
      (redirecting_factory_constructor_signature . (identifier) @name)])
   (method_declaration
     (method_signature
       [(factory_constructor_signature . (identifier) @name)
        (redirecting_factory_constructor_signature . (identifier) @name)]))]) @definition.constructor

(member_declaration
  [(declaration (function_signature name: (identifier) @name))
   (method_declaration (method_signature (function_signature name: (identifier) @name)))]) @definition.method
(member_declaration
  [(declaration (getter_signature name: (identifier) @name))
   (method_declaration (method_signature (getter_signature name: (identifier) @name)))]) @definition.getter
(member_declaration
  [(declaration (setter_signature name: (identifier) @name))
   (method_declaration (method_signature (setter_signature name: (identifier) @name)))]) @definition.setter

(library_name) @header
(import_or_export) @header
(part_directive) @header
(part_of_directive) @header
(top_level_variable_declaration) @header
