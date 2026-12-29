//! One job: reading a call's arguments as its tool's schema means them.
//!
//! Some models write the numbers inside a nested object as text, an empty list as empty text, or
//! an object as its JSON in a string. The schema says what was meant, and a tool that refused
//! would be called again the same way. Nothing else is guessed: a value the schema already
//! allows, or that does not read as what it asks for, reaches the tool as it came.
use serde_json::{Map, Value};

pub(super) fn read_as(schema: &Map<String, Value>, arguments: &mut Map<String, Value>) {
    let root = Value::Object(schema.clone());
    let mut value = Value::Object(std::mem::take(arguments));
    fit(&root, &root, &mut value, 0);
    if let Value::Object(fitted) = value {
        *arguments = fitted;
    }
}

/// Deeper than any argument; a schema that names itself ends here.
const DEEPEST: usize = 32;

fn fit(root: &Value, schema: &Value, value: &mut Value, depth: usize) {
    if depth > DEEPEST {
        return;
    }
    let mut shapes = Vec::new();
    shapes_of(root, schema, value, &mut shapes, 0);
    if let Value::String(text) = value
        && !shapes.iter().any(|shape| allows(shape, "string"))
        && let Some(meant) = meant(&shapes, text)
    {
        *value = meant;
    }
    match value {
        Value::Object(fields) => {
            for (name, field) in fields {
                let known = shapes.iter().find_map(|shape| {
                    shape
                        .get("properties")
                        .and_then(|properties| properties.get(name))
                        .or_else(|| shape.get("additionalProperties").filter(|s| s.is_object()))
                });
                if let Some(schema) = known {
                    fit(root, schema, field, depth + 1);
                }
            }
        }
        Value::Array(items) => {
            if let Some(schema) = shapes.iter().find_map(|shape| shape.get("items")) {
                for item in items {
                    fit(root, schema, item, depth + 1);
                }
            }
        }
        _ => {}
    }
}

/// The plain schemas `schema` stands for, without the branches `value` contradicts: an
/// operation's `op` names its branch.
fn shapes_of<'a>(
    root: &'a Value,
    schema: &'a Value,
    value: &Value,
    shapes: &mut Vec<&'a Value>,
    depth: usize,
) {
    if depth > DEEPEST || contradicts(schema, value) {
        return;
    }
    shapes.push(schema);
    if let Some(named) = schema.get("$ref").and_then(Value::as_str)
        && let Some(named) = named.strip_prefix('#').and_then(|at| root.pointer(at))
    {
        shapes_of(root, named, value, shapes, depth + 1);
    }
    for of in ["anyOf", "oneOf", "allOf"] {
        for branch in schema
            .get(of)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            shapes_of(root, branch, value, shapes, depth + 1);
        }
    }
}

fn contradicts(schema: &Value, value: &Value) -> bool {
    let (Some(properties), Some(fields)) = (
        schema.get("properties").and_then(Value::as_object),
        value.as_object(),
    ) else {
        return false;
    };
    properties.iter().any(|(name, property)| {
        let Some(given) = fields.get(name) else {
            return false;
        };
        if let Some(only) = property.get("const") {
            return only != given;
        }
        let some = property.get("enum").and_then(Value::as_array);
        some.is_some_and(|some| !some.contains(given))
    })
}

fn allows(shape: &Value, kind: &str) -> bool {
    let is = |value: &Value| match kind {
        "string" => value.is_string(),
        "integer" | "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        _ => false,
    };
    match shape.get("type") {
        Some(Value::String(one)) => one == kind,
        Some(Value::Array(some)) => some.iter().any(|one| one == kind),
        _ => {
            shape.get("const").is_some_and(is)
                || shape
                    .get("enum")
                    .and_then(Value::as_array)
                    .is_some_and(|values| values.iter().any(is))
        }
    }
}

/// What `text` says as something the shapes ask for.
fn meant(shapes: &[&Value], text: &str) -> Option<Value> {
    let wants = |kind: &str| shapes.iter().any(|shape| allows(shape, kind));
    let text = text.trim();
    if text.is_empty() {
        return wants("array").then(|| Value::Array(Vec::new()));
    }
    let read: Value = serde_json::from_str(text).ok()?;
    let fits = match &read {
        Value::Number(number) => {
            wants("number") || wants("integer") && (number.is_i64() || number.is_u64())
        }
        Value::Bool(_) => wants("boolean"),
        Value::Array(_) => wants("array"),
        Value::Object(_) => wants("object"),
        Value::Null => wants("null"),
        Value::String(_) => false,
    };
    fits.then_some(read)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_and_lists_written_as_text_read_as_the_schema_means_them() {
        let schema = json!({
            "properties": {
                "ops": {"type": "array", "items": {"$ref": "#/$defs/Op"}},
                "note": {"type": "string"}
            },
            "$defs": {
                "Op": {"oneOf": [
                    {"type": "object", "properties": {
                        "op": {"const": "add"}, "number": {"type": "integer"},
                        "reads": {"type": "array", "items": {"type": "string"}},
                        "effort": {"type": ["string", "null"]}}},
                    {"type": "object", "properties": {
                        "op": {"const": "name"}, "number": {"type": "string"}}}
                ]}
            }
        });
        let mut arguments = json!({
            "ops": [
                {"op": "add", "number": "1", "reads": "", "effort": "2"},
                {"op": "name", "number": "1"},
                {"op": "add", "number": "one", "reads": "[\"a\"]"}
            ],
            "note": "7"
        });
        read_as(
            schema.as_object().unwrap(),
            arguments.as_object_mut().unwrap(),
        );
        assert_eq!(
            arguments,
            json!({
                "ops": [
                    {"op": "add", "number": 1, "reads": [], "effort": "2"},
                    {"op": "name", "number": "1"},
                    {"op": "add", "number": "one", "reads": ["a"]}
                ],
                "note": "7"
            })
        );
    }
}
