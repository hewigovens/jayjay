; Consume complete attributes so a type-like substring in another value cannot select a script language.
((script_element (start_tag) @_tag (raw_text) @injection.content)
 (#not-match? @_tag "(?i)^<script(?:[[:space:]]+[^[:space:]/>='\"]+(?:[[:space:]]*=[[:space:]]*(?:'[^']*'|\"[^\"]*\"|[^[:space:]\"'>]+))?)*[[:space:]]+type[[:space:]=/>]")
 (#set! injection.language "javascript"))

((script_element
   (start_tag (attribute (attribute_name) @_type . [
     (attribute_value) @_value
     (quoted_attribute_value (attribute_value)? @_value)
   ]? .))
   (raw_text) @injection.content)
 (#match? @_type "(?i)^type$")
 (#match? @_value "(?i)^(module|[[:space:]]*((application|text)/(x-)?(java|ecma)script|text/(javascript1[.][0-5]|jscript|livescript))[[:space:]]*)$")
 (#set! injection.language "javascript"))

((style_element (raw_text) @injection.content)
 (#set! injection.language "css"))
