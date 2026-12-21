; Elixir. Todo es una llamada: `defmodule`, `def`, `defp`, `defmacro`… y los tests de ExUnit
; (`test "nombre" do`).

(call target: (identifier) @_k (arguments (alias) @name)
  (#any-of? @_k "defmodule" "defprotocol" "defimpl")) @definition.module
(call target: (identifier) @_k
  (arguments [
    (call target: (identifier) @name)
    (identifier) @name
    (binary_operator left: (call target: (identifier) @name))])
  (#any-of? @_k "def" "defp" "defmacro" "defmacrop" "defguard" "defguardp" "defdelegate" "defn" "defnp")) @definition.function
((call target: (identifier) @_k (arguments . (string (quoted_content) @name))
  (#any-of? @_k "test" "describe")) @definition.function @test)
