; Rust. Las funciones dentro de `impl`/`trait` pasan a `method` por la regla genérica.

(function_item name: (identifier) @name) @definition.fn
(function_signature_item name: (identifier) @name) @definition.fn
(struct_item name: (type_identifier) @name) @definition.struct
(union_item name: (type_identifier) @name) @definition.union
(enum_item name: (type_identifier) @name) @definition.enum
(macro_definition name: (identifier) @name) @definition.macro
(trait_item name: (type_identifier) @name) @definition.trait
(impl_item type: (_) @name) @definition.impl
(mod_item name: (identifier) @name body: (declaration_list)) @definition.mod

(use_declaration) @header
(const_item) @header
(static_item) @header
(extern_crate_declaration) @header
(type_item) @header
(inner_attribute_item) @header
(mod_item !body) @header
