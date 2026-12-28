//! The video of a channel announcement that has a field of its own beside the text; further videos stay in the text.

use std::ops::Range;

use super::{Site, Video};

/// The size of the field before the user changes it.
pub const USUAL_SIZE: (u32, u32) = (400, 300);

/// Tag name, attribute and site.
pub const TAGS: [(&str, &str, Site); 3] = [("yt", "data-yt", Site::YouTube), ("tw", "data-tw", Site::Twitch), ("kick", "data-kick", Site::Kick)];

/// The first video of an announcement, and the text without it.
pub fn split(announcement: &str) -> (Option<Video>, String) {
    match find(announcement) {
        Some((video, range)) => (Some(video), format!("{}{}", &announcement[..range.start], &announcement[range.end..])),
        None => (None, announcement.to_owned()),
    }
}

/// The video is saved in front of the text. Markdown on the line of a tag gets no looks, so such a text starts below an empty line.
pub fn join(video: Option<&Video>, text: &str) -> String {
    let Some(video) = video else { return text.to_owned() };
    let is_apart = text.starts_with(|c: char| c != '<' && !c.is_whitespace());
    format!("{}{}{text}", video.tag(), if is_apart { "\n\n" } else { "" })
}

fn find(text: &str) -> Option<(Video, Range<usize>)> {
    text.match_indices('<').find_map(|(start, _)| {
        let rest = &text[start + 1..];
        let (name, attribute_name, site) = TAGS.into_iter().find(|(name, ..)| rest.strip_prefix(name).is_some_and(|rest| rest.starts_with(char::is_whitespace)))?;
        let (tag, after) = rest.split_once('>')?;
        let end = format!("</{name}>");
        after.starts_with(&end).then_some(())?;
        let size = attribute(tag, "width").zip(attribute(tag, "height")).and_then(|(width, height)| read_size(width, height));
        let video = Video { size, ..Video::new(site, attribute(tag, attribute_name)?)? };
        Some((video, start..start + 1 + tag.len() + 1 + end.len()))
    })
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = tag.split_once(&format!(" {name}="))?;
    rest.strip_prefix(['\'', '"'])?.split_once(['\'', '"']).map(|(value, _)| value)
}

impl Video {
    /// The video of an address as people copy it, with or without `https://`.
    pub fn from_address(address: &str) -> Option<Self> {
        let address = address.trim();
        let rest = match address.split_once("://") {
            Some((scheme, rest)) if ["http", "https"].iter().any(|known| scheme.eq_ignore_ascii_case(known)) => rest,
            _ => address,
        };
        let rest = rest.split('#').next()?;
        let (place, query) = rest.split_once('?').unwrap_or((rest, ""));
        let mut parts = place.split('/').filter(|part| !part.is_empty());
        let host = parts.next()?.to_ascii_lowercase();
        let parts: Vec<&str> = parts.collect();
        match (host.strip_prefix("www.").unwrap_or(&host), &parts[..]) {
            ("youtu.be", [id]) => Self::new(Site::YouTube, id),
            ("youtube.com" | "m.youtube.com" | "music.youtube.com", ["watch"]) => Self::new(Site::YouTube, query.split('&').find_map(|part| part.strip_prefix("v="))?),
            ("youtube.com" | "m.youtube.com" | "music.youtube.com", ["shorts" | "live" | "embed", id]) => Self::new(Site::YouTube, id),
            ("twitch.tv" | "m.twitch.tv", [id]) => Self::new(Site::Twitch, id),
            ("kick.com", [id]) => Self::new(Site::Kick, id),
            _ => None,
        }
    }

    /// The way it is written in messages and announcements.
    pub fn tag(&self) -> String {
        let (name, attribute, _) = TAGS.into_iter().find(|(.., site)| *site == self.site).unwrap_or(TAGS[0]);
        let size = self.size.map_or(String::new(), |(width, height)| format!(" width='{width}' height='{height}'"));
        format!("<{name} {attribute}='{}'{size}></{name}>", self.id)
    }
}

/// The size in a tag; both must be whole numbers.
pub fn read_size(width: &str, height: &str) -> Option<(u32, u32)> {
    Some(limit(width.parse().ok()?, height.parse().ok()?))
}

/// The nearest size that is allowed.
pub fn limit(width: u32, height: u32) -> (u32, u32) {
    (width.clamp(100, 1024), height.clamp(60, 768))
}

#[cfg(test)]
mod tests {
    use super::*;

    const YOUTUBE: &str = "<yt data-yt='abc-1_2'></yt>";
    const TWITCH: &str = "<tw data-tw='some_channel'></tw>";
    const KICK: &str = "<kick data-kick='someone'></kick>";
    const SIZED: &str = "<yt data-yt='abc-1_2' width='400' height='300'></yt>";

    fn video(site: Site, id: &str) -> Video {
        Video::new(site, id).unwrap()
    }

    #[test]
    fn every_usual_address_of_a_youtube_video_is_recognized() {
        let addresses = [
            "youtube.com/watch?v=aB3-x_Y9z01",
            "youtube.com/watch?list=PL1&v=aB3-x_Y9z01&index=2",
            "youtube.com/watch/?v=aB3-x_Y9z01#t=10",
            "youtu.be/aB3-x_Y9z01?t=42",
            "youtube.com/shorts/aB3-x_Y9z01/?feature=share",
            "youtube.com/live/aB3-x_Y9z01?si=abc",
            "youtube.com/embed/aB3-x_Y9z01",
            "YouTube.COM/watch?v=aB3-x_Y9z01",
        ];
        for address in addresses {
            for start in ["https://", "http://", "HTTPS://", "", "https://www.", "  "] {
                assert_eq!(Video::from_address(&format!("{start}{address}")), Some(video(Site::YouTube, "aB3-x_Y9z01")), "{start}{address}");
            }
        }
        for address in ["m.youtube.com/watch?v=aB3-x_Y9z01", "music.youtube.com/watch?v=aB3-x_Y9z01&feature=share"] {
            assert_eq!(Video::from_address(address), Some(video(Site::YouTube, "aB3-x_Y9z01")), "{address}");
        }
    }

    #[test]
    fn the_address_of_a_channel_is_recognized() {
        for address in ["twitch.tv/some_Channel", "https://www.twitch.tv/some_Channel/", "Twitch.TV/some_Channel#chat", "https://m.twitch.tv/some_Channel?sr=a"] {
            assert_eq!(Video::from_address(address), Some(video(Site::Twitch, "some_Channel")), "{address}");
        }
        for address in ["kick.com/some_Channel", "https://www.kick.com/some_Channel/", "KICK.com/some_Channel?ref=b"] {
            assert_eq!(Video::from_address(address), Some(video(Site::Kick, "some_Channel")), "{address}");
        }
    }

    #[test]
    fn other_addresses_are_not_recognized() {
        let others = [
            "", "   ", "hello", "aB3-x_Y9z01", "https://evil.example/youtube.com/watch?v=x", "https://evil.example/?u=https://youtu.be/x",
            "https://youtube.com.evil.example/watch?v=x", "https://notyoutube.com/watch?v=x", "https://youtube.com@evil.example/watch?v=x",
            "https://evil.example#youtube.com/watch?v=x", "javascript://youtube.com/watch?v=x", "https://vimeo.com/123", "https://youtube.com/",
            "https://youtube.com/watch", "https://youtube.com/watch?v=", "https://youtube.com/watch?v=a%20b", "https://youtube.com/watch?v=a\"b",
            "https://youtube.com/@someone", "https://youtube.com/@someone/live", "https://youtube.com/playlist?list=PL1", "https://youtube.com/shorts/",
            "https://youtu.be/", "https://twitch.tv/", "https://twitch.tv/videos/123", "https://kick.com/", "https://kick.com/video/123",
        ];
        for address in others {
            assert_eq!(Video::from_address(address), None, "{address}");
        }
    }

    #[test]
    fn the_first_video_goes_to_the_field_and_the_others_stay_in_the_text() {
        let youtube = || Some(video(Site::YouTube, "abc-1_2"));
        let kick = || Some(video(Site::Kick, "someone"));
        let sized = Video { size: Some((400, 300)), ..video(Site::YouTube, "abc-1_2") };
        let cases = [
            ("<p>a</p>".to_owned(), None, "<p>a</p>".to_owned()),
            (String::new(), None, String::new()),
            (format!("<p>a</p>{YOUTUBE}<p>b</p>"), youtube(), "<p>a</p><p>b</p>".to_owned()),
            (format!("{YOUTUBE}<p>a</p>{YOUTUBE}"), youtube(), format!("<p>a</p>{YOUTUBE}")),
            (format!("<p>a</p>{KICK}{TWITCH}<p>b</p>"), kick(), format!("<p>a</p>{TWITCH}<p>b</p>")),
            (format!("{SIZED}<p>a</p>"), Some(sized), "<p>a</p>".to_owned()),
            ("<tw data-tw=\"some_channel\"></tw>".to_owned(), Some(video(Site::Twitch, "some_channel")), String::new()),
            (format!("<yt data-yt='a b'></yt>{KICK}"), kick(), "<yt data-yt='a b'></yt>".to_owned()),
        ];
        for (announcement, video, text) in cases {
            assert_eq!(split(&announcement), (video, text), "{announcement}");
        }
    }

    #[test]
    fn the_video_is_saved_in_front_of_the_text() {
        let youtube = video(Site::YouTube, "abc-1_2");
        assert_eq!(join(None, "<p>a</p>"), "<p>a</p>");
        assert_eq!(join(Some(&youtube), "<p>a</p>"), format!("{YOUTUBE}<p>a</p>"));
        assert_eq!(join(Some(&youtube), "# a"), format!("{YOUTUBE}\n\n# a"), "Markdown on the line of a tag has no looks");
        for saved in [format!("{KICK}<p>a</p>{TWITCH}"), format!("{SIZED}<p>a</p>"), "<p>a</p>".to_owned(), String::new()] {
            let (video, text) = split(&saved);
            assert_eq!(join(video.as_ref(), &text), saved);
        }
    }

    #[test]
    fn a_size_becomes_the_nearest_one_that_is_allowed() {
        assert_eq!(limit(400, 300), (400, 300));
        assert_eq!(limit(1, 1), (100, 60));
        assert_eq!(limit(99_999, 99_999), (1024, 768));
        let size = |tag: &str| split(tag).0.unwrap().size;
        assert_eq!(size("<yt data-yt='abc' width='5' height='5000'></yt>"), Some((100, 768)));
        assert_eq!(size("<yt data-yt='abc' width='400'></yt>"), None);
        assert_eq!(size("<yt data-yt='abc' width='1.5' height='50%'></yt>"), None);
    }
}
