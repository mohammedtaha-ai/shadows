(class_specifier name: (type_identifier) @name body: (_)) @class
(struct_specifier name: (type_identifier) @name body: (_)) @struct
(union_specifier name: (type_identifier) @name body: (_)) @struct
(enum_specifier name: (type_identifier) @name body: (_)) @enum
(namespace_definition name: (namespace_identifier) @name) @module
(type_definition declarator: (type_identifier) @name) @type
(alias_declaration name: (type_identifier) @name) @type
(function_definition declarator: (function_declarator declarator: [(identifier) (field_identifier) (destructor_name)] @name)) @function
(function_definition declarator: (function_declarator
  declarator: (qualified_identifier scope: (_) @owner name: [(identifier) (destructor_name)] @name))) @method
(function_definition declarator: (_ (function_declarator declarator: [(identifier) (field_identifier)] @name))) @function
(function_definition declarator: (_ (function_declarator
  declarator: (qualified_identifier scope: (_) @owner name: (identifier) @name)))) @method
(field_declaration declarator: (function_declarator declarator: (field_identifier) @name)) @method
