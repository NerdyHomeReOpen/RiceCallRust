//! Links to the page of the website that leads into a voice group. The App shows them as a card with the name of the group.

use std::{cell::RefCell, collections::HashMap};

use crate::data::Id;

/// Texts from before the address of the website changed still have the second one.
const HOSTS: [&str; 2] = ["ricecall.com", "ricecall.com.tw"];

/// Number and name of a voice group; `None` when there is none.
type Found = Option<(Id, String)>;

thread_local! {
    /// What is known about the groups with these numbers. `None` is still being looked for.
    static KNOWN: RefCell<HashMap<String, Option<Found>>> = RefCell::default();
    static WANTED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The path and the query of an address of the website.
fn page(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let (host, page) = rest.split_once('/')?;
    let page = page.split('#').next()?;
    HOSTS.contains(&host).then(|| page.split_once('?').unwrap_or((page, "")))
}

pub fn is_invite(url: &str) -> bool {
    page(url).is_some_and(|(path, _)| path == "join")
}

/// The number of the voice group in such a link.
pub fn number(url: &str) -> Option<String> {
    let (_, query) = page(url)?;
    let number = query.split('&').find_map(|part| part.strip_prefix("serverDisplayId="))?;
    (!number.is_empty()).then(|| number.to_owned())
}

/// What is known about a voice group. The first time it is noted that somebody has to look for it.
pub fn get(number: &str) -> Found {
    KNOWN.with_borrow_mut(|known| match known.get(number) {
        Some(found) => found.clone().flatten(),
        None => {
            known.insert(number.to_owned(), None);
            WANTED.with_borrow_mut(|wanted| wanted.push(number.to_owned()));
            None
        }
    })
}

pub fn wanted() -> Vec<String> {
    WANTED.take()
}

pub fn put(number: String, found: Found) {
    KNOWN.with_borrow_mut(|known| known.insert(number, Some(found)));
}

pub fn forget() {
    KNOWN.take();
    WANTED.take();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_links_to_the_page_of_the_website_are_invitations() {
        assert_eq!(number("https://ricecall.com/join?serverDisplayId=123").as_deref(), Some("123"));
        assert_eq!(number("http://ricecall.com.tw/join?a=b&serverDisplayId=77#top").as_deref(), Some("77"));
        assert!(is_invite("https://ricecall.com/join") && number("https://ricecall.com/join").is_none());
        for url in ["https://ricecall.com/joins?serverDisplayId=1", "https://evil.com/join?serverDisplayId=1", "ftp://ricecall.com/join", "https://ricecall.com.evil.com/join", "ricecall.com/join"] {
            assert!(!is_invite(url), "{url}");
        }
    }

    #[test]
    fn a_voice_group_is_looked_for_once() {
        forget();
        assert_eq!((get("1"), get("1"), wanted()), (None, None, vec!["1".to_owned()]));
        put("1".into(), Some((5, "S".into())));
        assert_eq!((get("1"), wanted()), (Some((5, "S".into())), vec![]));
    }
}
