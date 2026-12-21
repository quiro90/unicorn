; Svelte. Como Vue: el `<script>` se analiza con la gramática de JS o TS.

((script_element
   (start_tag (attribute (attribute_name) @_a (quoted_attribute_value (attribute_value) @_l)))
   (raw_text) @injection.typescript)
 (#eq? @_a "lang") (#any-of? @_l "ts" "typescript"))
(script_element (raw_text) @injection.javascript)
