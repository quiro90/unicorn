; HCL y Terraform. El nombre de un bloque es su última etiqueta (`resource "tipo" "nombre"`).

((block (identifier) @_t (string_lit) (string_lit (template_literal) @name) . (block_start))
  @definition.resource (#any-of? @_t "resource" "data"))
((block (identifier) @_t . (string_lit (template_literal) @name) . (block_start))
  @definition.module (#eq? @_t "module"))
((block (identifier) @_t . (string_lit (template_literal) @name) . (block_start))
  @definition.variable (#any-of? @_t "variable" "output"))
((block (identifier) @_t . (string_lit (template_literal) @name) . (block_start))
  @definition.provider (#eq? @_t "provider"))
((block (identifier) @name . (string_lit) . (block_start))
  @definition.block (#not-any-of? @name "resource" "data" "module" "variable" "output" "provider"))

((block (identifier) @_t) @header (#any-of? @_t "terraform" "locals"))
