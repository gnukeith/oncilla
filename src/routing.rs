//! Decide from the current user input alone, before contacting a provider.
use crate::Bot;
use anyhow::{Context, Result, ensure};

fn strip_phrase<'a>(text: &'a str, phrases: &[&str]) -> Option<&'a str> {
    phrases.iter().find_map(|phrase| {
        let (head, tail) = text.split_at_checked(phrase.len())?;
        (head.eq_ignore_ascii_case(phrase)
            && (tail.is_empty() || tail.starts_with(char::is_whitespace)))
        .then(|| tail.trim_start())
    })
}

fn request(text: &str) -> &str {
    let text = strip_phrase(text, &["can you", "could you", "would you"]).unwrap_or(text);
    strip_phrase(text, &["please"]).unwrap_or(text)
}

fn dm_request(text: &str) -> Option<&str> {
    strip_phrase(
        request(text),
        &[
            "dm",
            "/dm",
            "send a dm to",
            "send dm to",
            "send a direct message to",
            "direct message",
        ],
    )
}

// Match a whole display name, preserving the original case and punctuation of the payload.
fn recipient<'a>(rest: &'a str, bots: &[Bot]) -> Result<Option<(usize, &'a str)>> {
    let mut matches = bots.iter().enumerate().filter_map(|(ix, bot)| {
        let name = bot.name.trim();
        let rest = if name.starts_with('@') {
            rest
        } else {
            rest.strip_prefix('@').unwrap_or(rest)
        };
        let end = rest
            .char_indices()
            .nth(name.chars().count())
            .map_or(rest.len(), |(i, _)| i);
        let (head, tail) = rest.split_at(end);
        (head.to_lowercase() == name.to_lowercase()
            && (tail.is_empty()
                || tail.starts_with([':', ','])
                || tail.starts_with(char::is_whitespace)))
        .then_some((ix, tail.trim_start()))
    });
    let first = matches.next();
    ensure!(
        matches.next().is_none(),
        "More than one bot matches. Choose a unique name or use Ask another bot."
    );
    Ok(first)
}

pub fn direct_message<'a>(text: &'a str, bots: &[Bot]) -> Result<Option<(usize, &'a str)>> {
    let Some(rest) = dm_request(text) else {
        return Ok(None);
    };
    let (ix, tail) = recipient(rest, bots)?
        .context("Unknown bot. Use DM followed by a bot name from the sidebar and a message.")?;
    let body = tail
        .strip_prefix([':', ','])
        .map(str::trim_start)
        .or_else(|| strip_phrase(tail, &["and say", "saying", "say"]))
        .unwrap_or(tail);
    ensure!(!body.is_empty(), "Include a message after the bot name.");
    Ok(Some((ix, body)))
}

// Only an instruction in the user's own message can choose a recipient. Require
// an explicit request verb or "<name> should ..." to distinguish mentions.
fn assignment<'a>(text: &'a str, bots: &[Bot]) -> Result<Option<(usize, &'a str)>> {
    let text = request(text);
    let text =
        strip_phrase(text, &["i need you to", "i want you to", "i'd like you to"]).unwrap_or(text);
    let text = request(text);
    let directed = strip_phrase(
        text,
        &[
            "send to",
            "send this to",
            "ask",
            "tell",
            "have",
            "get",
            "let",
        ],
    );
    let target = directed.unwrap_or(text);
    let target = strip_phrase(target, &["the"]).unwrap_or(target);
    let Some((ix, tail)) = recipient(target, bots)? else {
        return Ok(None);
    };
    let body = if let Some(body) = strip_phrase(tail, &["should"]) {
        body
    } else if directed.is_some() {
        strip_phrase(tail, &["to", "and ask them to"]).unwrap_or(tail)
    } else {
        return Ok(None);
    };
    let body = body.trim_start_matches([':', ',']).trim_start();
    ensure!(!body.is_empty(), "Include a task after the bot name.");
    Ok(Some((ix, body)))
}

// Split only when the next clause actually assigns work to a named bot.
// Keep ordinary conjunctions and quoted instructions inside the task.
fn next_assignment<'a>(body: &'a str, bots: &[Bot]) -> Result<Option<(usize, usize, &'a str)>> {
    let mut quote = None;
    for (pos, ch) in body.char_indices() {
        if let Some(end) = quote {
            if ch == end {
                quote = None;
            }
            continue;
        }
        if matches!(ch, '"' | '“' | '`') {
            quote = Some(if ch == '“' { '”' } else { ch });
            continue;
        }
        if !matches!(ch, ',' | ';' | '.' | '\n' | ' ') {
            continue;
        }
        let rest = body[pos + 1..].trim_start();
        let next = strip_phrase(rest, &["and then", "then", "and"]);
        if ch == ' ' && next.is_none() {
            continue;
        }
        if let Some((ix, task)) = assignment(next.unwrap_or(rest), bots)? {
            return Ok(Some((pos, ix, task)));
        }
    }
    Ok(None)
}

pub fn assignments<'a>(text: &'a str, bots: &[Bot]) -> Result<Vec<(usize, &'a str)>> {
    let Some((mut ix, mut body)) = assignment(text, bots)? else {
        return Ok(vec![]);
    };
    let mut steps = vec![];
    while let Some((pos, next_ix, next_body)) = next_assignment(body, bots)? {
        let task = body[..pos].trim();
        ensure!(!task.is_empty(), "Include a task for each bot.");
        steps.push((ix, task));
        ix = next_ix;
        body = next_body;
    }
    steps.push((ix, body));
    Ok(steps)
}

pub fn lookup_subject(task: &str) -> Option<&str> {
    strip_phrase(
        request(task),
        &[
            "search the web for",
            "search online for",
            "search for",
            "search up",
            "look up",
            "research",
            "search",
        ],
    )
    .filter(|subject| !subject.is_empty())
}

pub fn wants_web(text: &str) -> bool {
    if dm_request(text).is_some() {
        return false;
    }
    // Prefer chat unless the prompt asks for a lookup or signals a need for fresh results.
    let lower = text.to_lowercase().replace('’', "'");
    let text = request(&lower);
    let contains = |phrases: &[&str]| phrases.iter().any(|phrase| text.contains(phrase));
    if contains(&[
        "don't search",
        "do not search",
        "without searching",
        "no web search",
        "don't browse",
        "do not browse",
        "without browsing",
        "without the web",
    ]) {
        return false;
    }
    if matches!(
        text.trim_end_matches('?'),
        "search" | "search the web" | "browse the web" | "look online"
    ) {
        return false;
    }
    if strip_phrase(
        text,
        &[
            "search",
            "google",
            "look up",
            "browse the web",
            "find sources",
            "find me",
            "look online",
            "research",
        ],
    )
    .is_some()
        || contains(&["search the web for", "look online for", "online sources"])
    {
        return true;
    }
    let first = text.split_whitespace().next().unwrap_or_default();
    if matches!(
        first,
        "write" | "rewrite" | "draft" | "translate" | "summarize" | "explain" | "brainstorm"
    ) || contains(&[
        "your current",
        "my current",
        "this chat",
        "this conversation",
    ]) {
        return false;
    }
    text.split(|c: char| !c.is_alphanumeric()).any(|w| {
        matches!(
            w,
            "latest"
                | "current"
                | "news"
                | "weather"
                | "forecast"
                | "nearby"
                | "prices"
                | "recipe"
                | "recipes"
        )
    }) || contains(&["near me", "open now", "price of", "today's"])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_chat_stays_out_of_search() {
        for text in [
            "Who are you?",
            "Can you search the web?",
            "How are you today?",
            "What's your current model?",
            "What other bots can I DM?",
            "Please DM Researcher and say check the latest news",
            "Explain binary search",
            "Write a poem about the weather",
            "Don’t search for the latest prices",
            "Describe this image.",
        ] {
            assert!(!wants_web(text), "{text}");
        }
        for text in [
            "Can you please search for sourdough?",
            "Look up the tallest mountain",
            "What is the weather tomorrow?",
            "Coffee near me",
            "Show me soup recipes",
            "What's the latest release?",
        ] {
            assert!(wants_web(text), "{text}");
        }
    }

    #[test]
    fn assignments_follow_named_clauses_only() -> Result<()> {
        let db = crate::Store::init(rusqlite::Connection::open_in_memory()?)?;
        let mut bots = db.bots()?;
        let request = "Please send to Researcher to search up lunar eclipses, and the Writer should write a story about the moon.";
        let steps = assignments(request, &bots)?;
        assert_eq!(
            steps,
            [
                (1, "search up lunar eclipses"),
                (2, "write a story about the moon.")
            ]
        );
        assert_eq!(lookup_subject(steps[0].1), Some("lunar eclipses"));
        assert_eq!(lookup_subject(steps[1].1), None);
        bots[1].name = "Écho Bot".into();
        assert_eq!(
            assignments(
                "Please ask Écho Bot to compare A and B, then have Writer summarize it",
                &bots
            )?,
            [(1, "compare A and B"), (2, "summarize it")]
        );
        assert_eq!(
            assignments(
                "Tell Writer to quote “one, then ask Écho Bot to help”",
                &bots
            )?
            .len(),
            1
        );
        for text in [
            "Who is Writer?",
            "How do I ask Writer to help?",
            "Don't ask Writer to help",
            "Writer and Écho Bot are bots",
            "Draft a DM to Writer",
        ] {
            assert!(assignments(text, &bots)?.is_empty(), "{text}");
        }
        Ok(())
    }

    #[test]
    fn dm_matches_profiles_and_preserves_the_message() -> Result<()> {
        let db = crate::Store::init(rusqlite::Connection::open_in_memory()?)?;
        let mut bots = db.bots()?;
        assert_eq!(
            direct_message("DM researcher and say hello", &bots)?,
            Some((1, "hello"))
        );
        bots[1].name = "Écho Bot".into();
        assert_eq!(
            direct_message("Please DM @ÉCHO Bot: Hello, Writer!", &bots)?,
            Some((1, "Hello, Writer!"))
        );
        assert_eq!(direct_message("How do I DM Writer?", &bots)?, None);
        for text in [
            "DM researcher hi",
            "DM Writerly hi",
            "DM Writer and say",
            "DM Writer:",
        ] {
            assert!(direct_message(text, &bots).is_err(), "{text}");
        }
        bots[1].name = "WRITER".into();
        assert!(direct_message("DM Writer: hello", &bots).is_err());
        Ok(())
    }
}
