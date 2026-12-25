use crate::{Address, Member, Messages};

impl Messages {
    /// The mention that reaches the person whatever their name is.
    pub(super) const PERSON: &str = "person";

    /// Whom `body` calls. `person` is the person's own name, which calls them too
    /// unless a member answers to it.
    pub(super) fn addresses(
        body: &str,
        members: &[Member],
        speaker: Option<&str>,
        person: Option<&str>,
    ) -> Vec<Address> {
        let tokens: Vec<_> = body
            .split(|ch: char| !(ch.is_alphanumeric() || matches!(ch, '@' | '-' | '_')))
            .filter_map(|token| token.strip_prefix('@'))
            .collect();
        let mut addressed: Vec<_> = members
            .iter()
            .filter(|member| Some(member.slug.as_str()) != speaker)
            .filter(|member| {
                tokens
                    .iter()
                    .any(|token| token.eq_ignore_ascii_case(&member.slug))
            })
            .map(|member| Address::Agent {
                slug: member.slug.clone(),
            })
            .collect();
        let named = person
            .map(str::to_lowercase)
            .filter(|name| members.iter().all(|member| member.slug != *name));
        let to_person = tokens.iter().any(|token| {
            token.eq_ignore_ascii_case(Self::PERSON)
                || named
                    .as_ref()
                    .is_some_and(|name| token.to_lowercase() == *name)
        });
        if speaker.is_none() && addressed.is_empty() && !to_person {
            addressed.extend(members.iter().map(|member| Address::Agent {
                slug: member.slug.clone(),
            }));
        }
        if to_person {
            addressed.push(Address::Person);
        }
        addressed
    }
}

#[cfg(test)]
mod tests {
    use crate::{Address, Member, Messages};

    fn member(slug: &str) -> Member {
        Member {
            slug: slug.into(),
            name: slug.into(),
            thread_id: core_threads::ThreadId::generate(),
        }
    }

    #[test]
    fn a_reply_that_calls_only_the_person_wakes_no_members() {
        let members = [member("alpha"), member("beta")];
        let calls = |body: &str, name| Messages::addresses(body, &members, Some("alpha"), name);
        assert_eq!(calls("@alpha @Person @beta-more", None), [Address::Person]);
        assert_eq!(calls("@سارة، ما رأيك؟", Some("سارة")), [Address::Person]);
        assert!(calls("@سارة", Some("Noor")).is_empty());
        assert!(calls("ordinary reply", Some("سارة")).is_empty());
    }

    #[test]
    fn a_member_with_the_persons_name_is_the_one_called() {
        let members = [member("alpha"), member("noor")];
        let noor = Address::Agent {
            slug: "noor".into(),
        };
        assert_eq!(
            Messages::addresses("@Noor", &members, Some("alpha"), Some("Noor")),
            [noor]
        );
    }

    #[test]
    fn no_mention_reaches_every_member() {
        let members = [member("alpha"), member("beta")];
        let all = [
            Address::Agent {
                slug: "alpha".into(),
            },
            Address::Agent {
                slug: "beta".into(),
            },
        ];
        assert_eq!(
            Messages::addresses("ordinary message", &members, None, None),
            all
        );
        assert_eq!(Messages::addresses("@outsider", &members, None, None), all);
    }

    #[test]
    fn a_person_address_alone_does_not_wake_members() {
        let members = [member("alpha"), member("beta")];
        assert_eq!(
            Messages::addresses("@person", &members, None, None),
            [Address::Person]
        );
    }
}
