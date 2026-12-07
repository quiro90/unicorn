; Vue. Lo que importa está en `<script>`: se analiza con la gramática de JS o TS
; (`@injection.<id>`), con las filas corridas a las del archivo.

((script_element
   (start_tag (attribute (attribute_name) @_a (quoted_attribute_value (attribute_value) @_l)))
   (raw_text) @injection.typescript)
 (#eq? @_a "lang") (#any-of? @_l "ts" "tsx"))
(script_element (raw_text) @injection.javascript)
