; Clojure. Las definiciones son listas que empiezan con `defn`, `defmacro`, `defprotocol`…

((list_lit . value: (sym_lit name: (sym_name) @_k) . value: (sym_lit name: (sym_name) @name))
  @definition.function
  (#any-of? @_k "defn" "defn-" "defmulti" "defmethod"))
((list_lit . value: (sym_lit name: (sym_name) @_k) . value: (sym_lit name: (sym_name) @name))
  @definition.macro
  (#eq? @_k "defmacro"))
((list_lit . value: (sym_lit name: (sym_name) @_k) . value: (sym_lit name: (sym_name) @name))
  @definition.interface
  (#any-of? @_k "defprotocol" "definterface"))
((list_lit . value: (sym_lit name: (sym_name) @_k) . value: (sym_lit name: (sym_name) @name))
  @definition.record
  (#any-of? @_k "defrecord" "deftype"))
((list_lit . value: (sym_lit name: (sym_name) @_k) . value: (sym_lit name: (sym_name) @name))
  @definition.function @test
  (#eq? @_k "deftest"))

((list_lit . value: (sym_lit name: (sym_name) @_k)) @header
  (#any-of? @_k "ns" "def" "require" "import"))
