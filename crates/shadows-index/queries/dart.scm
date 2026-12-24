(class_declaration name: (identifier) @name) @class
(mixin_declaration name: (identifier) @name) @class
(extension_declaration name: (identifier) @name) @class
(enum_declaration name: (identifier) @name) @enum
(type_alias (type_identifier) @name) @type
(function_declaration signature: (function_signature name: (identifier) @name)) @function
(method_declaration signature: (method_signature (function_signature name: (identifier) @name))) @method
(method_declaration signature: (method_signature (getter_signature name: (identifier) @name))) @property
