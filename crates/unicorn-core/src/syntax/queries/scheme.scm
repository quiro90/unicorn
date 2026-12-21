; Scheme. `(define (f x) …)` es una función; `(define x …)` es cabecera.

((list . (symbol) @_k . (list . (symbol) @name)) @definition.function
  (#any-of? @_k "define" "define*" "define-public"))
((list . (symbol) @_k . (symbol) @name . (list . (symbol) @_l)) @definition.function
  (#eq? @_k "define") (#eq? @_l "lambda"))
((list . (symbol) @_k . (symbol) @name) @definition.macro
  (#any-of? @_k "define-syntax" "define-macro"))
((list . (symbol) @_k . (symbol) @name) @definition.record
  (#eq? @_k "define-record-type"))

((program (list . (symbol) @_k . (symbol)) @header)
  (#eq? @_k "define"))
((list . (symbol) @_k) @header
  (#any-of? @_k "import" "use-modules" "require" "define-module" "define-library"))
