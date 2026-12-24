(class_definition name: (identifier) @name) @class
(function_definition name: (identifier) @name) @function
(module (expression_statement (assignment left: (identifier) @name) @constant))
(call function: (identifier) @route.method
  arguments: (argument_list . (string) @route.path . (_))) @route
