; Solidity.

(contract_declaration name: (identifier) @name) @definition.contract
(interface_declaration name: (identifier) @name) @definition.interface
(library_declaration name: (identifier) @name) @definition.library
(struct_declaration name: (identifier) @name) @definition.struct
(enum_declaration name: (identifier) @name) @definition.enum
(function_definition name: (identifier) @name) @definition.function
(modifier_definition name: (identifier) @name) @definition.modifier
(event_definition name: (identifier) @name) @definition.event
(constructor_definition "constructor" @name) @definition.constructor

(pragma_directive) @header
(import_directive) @header
