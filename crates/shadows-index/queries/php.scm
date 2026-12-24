(class_declaration name: (name) @name) @class
(interface_declaration name: (name) @name) @interface
(trait_declaration name: (name) @name) @trait
(enum_declaration name: (name) @name) @enum
(function_definition name: (name) @name) @function
(method_declaration name: (name) @name) @method
(program (const_declaration (const_element (name) @name)) @constant)
(scoped_call_expression scope: (_) @route.on name: (name) @route.method
  arguments: (arguments . (argument [(string) (encapsed_string)] @route.path) . (_))) @route
(member_call_expression object: (_) @route.on name: (name) @route.method
  arguments: (arguments . (argument [(string) (encapsed_string)] @route.path) . (_))) @route
