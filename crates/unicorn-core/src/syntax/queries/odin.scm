; Odin. Las definiciones son constantes con nombre (`add :: proc(…)`).

(procedure_declaration . (identifier) @name) @definition.function
(struct_declaration . (identifier) @name) @definition.struct
(enum_declaration . (identifier) @name) @definition.enum
(union_declaration . (identifier) @name) @definition.union

(package_declaration) @header
(import_declaration) @header
