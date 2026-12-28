//! One job: how a saved provider's model is named among the CLI's own.
//!
//! A turn, a task's choice and what a harness remembers each keep one model id. A provider's
//! model is that id with its provider before it, so every place that keeps a model keeps where
//! it runs too, and two providers may offer a model of the same name.

const PREFIX: &str = "provider:";

/// `provider:{slug}/{model}`; a slug holds no `/`, a model may.
pub fn provider_model_id(slug: &str, model: &str) -> String {
    format!("{PREFIX}{slug}/{model}")
}

/// The provider and its own name for the model; `None` for a model of the CLI's account.
pub fn split_provider_model(id: &str) -> Option<(&str, &str)> {
    id.strip_prefix(PREFIX)?.split_once('/')
}

/// The provider `id` runs on; `None` is the account the CLI is signed in to.
pub(crate) fn provider_of(id: &str) -> Option<&str> {
    split_provider_model(id).map(|(slug, _)| slug)
}

/// The model's own name, as its provider or the CLI knows it.
pub fn model_name(id: &str) -> &str {
    split_provider_model(id).map_or(id, |(_, model)| model)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_with_slashes_keeps_its_name_and_an_account_model_has_no_provider() {
        let id = provider_model_id("openrouter", "z-ai/glm-5");
        assert_eq!(
            split_provider_model(&id),
            Some(("openrouter", "z-ai/glm-5"))
        );
        assert_eq!(model_name(&id), "z-ai/glm-5");
        assert_eq!(split_provider_model("sonnet"), None);
        assert_eq!(model_name("sonnet"), "sonnet");
    }
}
