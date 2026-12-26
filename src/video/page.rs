//! A small page at `http://localhost:<port>` that holds the player of the site in an `<iframe>`.
//!
//! Twitch plays only inside a page whose domain is in the address (`parent`), and YouTube needs to be told which page it is in.

use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::OnceLock,
    thread,
    time::Duration,
};

use wry::{NewWindowResponse, PermissionResponse, WebViewBuilder};

use super::{Site, Tell, Video, open_url};

/// What the pages of the sites may do besides showing themselves; the same as in the App.
const ALLOWED: &str = "accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture";

/// A page keeps the wheel for itself, though the players have nothing to scroll. Their frames give it to our page around them,
/// which gives it to the App.
const WHEEL: &str = "
if (window === top) {
    addEventListener('message', event => {
        if (typeof event.data?.ricecallWheel === 'number') window.ipc.postMessage(String(event.data.ricecallWheel));
    });
} else {
    addEventListener('wheel', event => {
        if (!event.defaultPrevented) top.postMessage({ ricecallWheel: event.deltaY }, '*');
    }, { passive: true });
}";

/// A web view for `video` that may do nothing but play it.
pub fn web_view(video: &Video, tell: Tell) -> Result<WebViewBuilder<'static>, String> {
    let ctx = tell.ctx.clone();
    let builder = WebViewBuilder::new()
        .with_url(address(video)?)
        .with_autoplay(true)
        .with_background_color((0, 0, 0, 255))
        // Nothing of the sites stays on the computer.
        .with_incognito(true)
        .with_focused(false)
        .with_initialization_script_for_main_only(WHEEL, false)
        .with_ipc_handler(move |request| match request.body().strip_prefix("report ") {
            Some(report) => println!("          {report}"),
            None => tell.wheel(request.body()),
        })
        .with_navigation_handler(|address| ["http://localhost:", "https://", "about:"].iter().any(|start| address.starts_with(start)))
        .with_new_window_req_handler(move |address, _| {
            if address.starts_with("https://") {
                open_url(&ctx, &address);
            }
            NewWindowResponse::Deny
        })
        .with_download_started_handler(|_, _| false)
        .with_permission_handler(|_| PermissionResponse::Deny);
    Ok(builder)
}

/// The address of the page with `video`. The first video starts the service for it, which stays until the program ends.
fn address(video: &Video) -> Result<String, String> {
    static PORT: OnceLock<Result<u16, String>> = OnceLock::new();
    let port = PORT.get_or_init(|| start().map_err(|error| format!("no page for videos: {error}"))).clone()?;
    let site = match video.site {
        Site::YouTube => "yt",
        Site::Twitch => "tw",
        Site::Kick => "kick",
    };
    Ok(format!("http://localhost:{port}/{site}/{}", video.id))
}

fn start() -> std::io::Result<u16> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let port = listener.local_addr()?.port();
    // `localhost` may also mean the newer kind of address.
    for listener in [Some(listener), TcpListener::bind(("::1", port)).ok()].into_iter().flatten() {
        thread::Builder::new().name("video page".into()).spawn(move || {
            for stream in listener.incoming().flatten() {
                // A page that is not asked for within the time is not needed any more.
                let _ = answer(stream);
            }
        })?;
    }
    Ok(port)
}

fn answer(mut stream: TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut lines = BufReader::new(&stream).lines();
    let request = lines.next().transpose()?.unwrap_or_default();
    // The rest of the request has to be read before the connection may close.
    while lines.next().transpose()?.is_some_and(|line| !line.is_empty()) {}
    let page = request.strip_prefix("GET /").and_then(|rest| rest.split(' ').next()).and_then(page);
    let (status, body) = match page {
        Some(page) => ("200 OK", page),
        None => ("404 Not Found", String::new()),
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: strict-origin-when-cross-origin\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; frame-src https:\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn page(path: &str) -> Option<String> {
    let (site, id) = path.split_once('/')?;
    let player = match site {
        "yt" => format!("https://www.youtube.com/embed/{id}?autoplay=1"),
        "tw" => format!("https://player.twitch.tv/?channel={id}&amp;autoplay=true&amp;parent=localhost"),
        "kick" => format!("https://player.kick.com/{id}"),
        _ => return None,
    };
    Video::new(Site::YouTube, id)?;
    Some(format!(
        "<!doctype html><title>RiceCall</title><style>html,body{{margin:0;height:100%;overflow:hidden;background:#000}}iframe{{display:block;width:100%;height:100%;border:0}}</style>\
         <iframe allow=\"{ALLOWED}\" src=\"{player}\"></iframe>"
    ))
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    #[test]
    fn it_gives_the_page_and_nothing_else() {
        let address = address(&Video::new(Site::Twitch, "some_channel").unwrap()).unwrap();
        let (host, path) = address.strip_prefix("http://localhost").unwrap().split_once('/').unwrap();
        let get = |path: &str| {
            let mut stream = TcpStream::connect(format!("127.0.0.1{host}")).unwrap();
            write!(stream, "GET /{path} HTTP/1.1\r\nHost: localhost{host}\r\n\r\n").unwrap();
            let mut answer = String::new();
            stream.read_to_string(&mut answer).unwrap();
            answer
        };
        let page = get(path);
        assert!(page.starts_with("HTTP/1.1 200 OK"));
        assert!(page.contains("https://player.twitch.tv/?channel=some_channel&amp;autoplay=true&amp;parent=localhost"));
        for path in ["", "yt/", "yt/a%22b", "yt/a/b", "other/a"] {
            assert!(get(path).starts_with("HTTP/1.1 404"), "{path}");
        }
    }
}
