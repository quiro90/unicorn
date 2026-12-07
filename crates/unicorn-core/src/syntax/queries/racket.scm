; Racket. Como Scheme, más `#lang` y `require` como cabecera.

((list . (symbol) @_k . (list . (symbol) @name)) @definition.function
  (#any-of? @_k "define" "define/contract" "define/public" "define/private" "define/override"))
((list . (symbol) @_k . (symbol) @name . (list . (symbol) @_l)) @definition.function
  (#eq? @_k "define") (#any-of? @_l "lambda" "λ"))
((list . (symbol) @_k . (symbol) @name) @definition.macro
  (#any-of? @_k "define-syntax" "define-syntax-rule"))
((list . (symbol) @_k . (symbol) @name) @definition.struct
  (#eq? @_k "struct"))

(extension) @header
((list . (symbol) @_k) @header
  (#any-of? @_k "require" "provide" "module"))
((program (list . (symbol) @_k . (symbol)) @header)
  (#eq? @_k "define"))
