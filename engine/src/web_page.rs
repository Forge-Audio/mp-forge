//! Reads one page of the open web for the AI, as the words on it.
//!
//! This is MP Forge itself going online, on the musician's own line, to an address the AI chose. So it only
//! ever reads, and only from the open web: never from this computer, from the network it is on, or from an
//! MPC, however the address is written and wherever a page sends it on to. Every address a name stands for
//! is checked at the moment the connection is made, so a name cannot be pointed somewhere else in between.
//!
//! Nothing is sent but the address asked for. No sign-in, no key and no cookie goes with it. A page is read
//! up to a size and for a time, and handed over as words, a stretch at a time.

use std::fmt;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;

use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

use crate::page_words;

const LONGEST_ADDRESS: usize = 2000;
const TIME_LIMIT: Duration = Duration::from_secs(30);
const MOST_BYTES_READ: u64 = 2 * 1024 * 1024;
/// How many letters of a page are handed over at a time.
pub const LETTERS_AT_A_TIME: usize = 40_000;
const MOST_TIMES_SENT_ON: u32 = 5;
const CALLS_ITSELF: &str = "MP-Forge (reads a page for the musician's AI)";
const ASKS_FOR_WORDS: &str = "text/html, text/plain;q=0.9, application/json;q=0.8, */*;q=0.1";
const HTTP_OK: std::ops::Range<u16> = 200..300;
/// Kinds of reply that are words although they do not say so with `text/`.
const WORDS_BY_ANOTHER_NAME: [&str; 3] = ["application/json", "application/xml", "application/xhtml+xml"];
const ENDINGS_OF_WORDS: [&str; 2] = ["+json", "+xml"];

/// Why a page was not read, in words the AI can act on.
#[derive(Debug, PartialEq, Eq)]
pub enum NotRead {
    NotAnAddress,
    NotOnTheOpenWeb,
    Refused(u16),
    NotWords(String),
    Unreachable(String),
    NothingThere,
}

impl fmt::Display for NotRead {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            NotRead::NotAnAddress => write!(formatter, "That is not an address of a web page. Give a full address that starts with https:// and names no port, no user and no password."),
            NotRead::NotOnTheOpenWeb => write!(formatter, "No page on the open web was found at that address. Only the open web can be read: never this computer, the network it is on, or an MPC."),
            NotRead::Refused(status) => write!(formatter, "The site answered with status {status} and gave no page. Try another address."),
            NotRead::NotWords(kind) => write!(formatter, "That address holds `{kind}`, which is not a page of words, so it was not read."),
            NotRead::Unreachable(cause) => write!(formatter, "The page could not be reached: {cause}"),
            NotRead::NothingThere => write!(formatter, "The page has no more words than you have already read."),
        }
    }
}

/// A stretch of a page's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub words: String,
    /// The letter the next stretch starts from, when the page goes on.
    pub goes_on_from: Option<usize>,
}

/// Reads the page at this address and hands over its words from the letter `from`.
pub fn read(address: &str, from: usize) -> Result<Page, NotRead> {
    let address = address_of_a_page(address)?;
    let reply = client().get(address.to_string()).header("accept", ASKS_FOR_WORDS).call().map_err(why_not_reached)?;
    if !HTTP_OK.contains(&reply.status().as_u16()) {
        return Err(NotRead::Refused(reply.status().as_u16()));
    }
    let kind = reply.body().mime_type().unwrap_or_default().to_ascii_lowercase();
    if !is_words(&kind) {
        return Err(NotRead::NotWords(kind));
    }
    let mut read = Vec::new();
    reply.into_body().into_reader().take(MOST_BYTES_READ).read_to_end(&mut read).map_err(|cause| NotRead::Unreachable(cause.to_string()))?;
    stretch_of(&words_in(&String::from_utf8_lossy(&read), &kind), from)
}

/// A client that goes nowhere but the open web, and never through a go-between whose address nobody checked.
fn client() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(TIME_LIMIT))
        .max_redirects(MOST_TIMES_SENT_ON)
        .proxy(None)
        .user_agent(CALLS_ITSELF)
        .build();
    ureq::Agent::with_parts(config, DefaultConnector::default(), OnlyTheOpenWeb)
}

/// Finds where a name leads, and keeps only the addresses that are on the open web. It is asked for every
/// connection, the first and each one a page sends on to.
#[derive(Debug)]
struct OnlyTheOpenWeb;

impl Resolver for OnlyTheOpenWeb {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        if !goes_to_the_usual_port(uri) {
            return Err(ureq::Error::HostNotFound);
        }
        let mut on_the_open_web = self.empty();
        let found = DefaultResolver::default().resolve(uri, config, timeout)?;
        found.iter().filter(|found| is_on_the_open_web(found.ip())).for_each(|open| on_the_open_web.push(*open));
        if on_the_open_web.is_empty() { Err(ureq::Error::HostNotFound) } else { Ok(on_the_open_web) }
    }
}

fn why_not_reached(error: ureq::Error) -> NotRead {
    match error {
        ureq::Error::HostNotFound => NotRead::NotOnTheOpenWeb,
        ureq::Error::BadUri(_) => NotRead::NotAnAddress,
        other => NotRead::Unreachable(other.to_string()),
    }
}

/// The address as it may be asked for. What comes after a `#` names a place on the page and is never sent.
fn address_of_a_page(written: &str) -> Result<Uri, NotRead> {
    let without_the_place = written.trim().split('#').next().unwrap_or_default();
    let address: Uri = without_the_place.parse().map_err(|_| NotRead::NotAnAddress)?;
    let is_of_the_web = matches!(address.scheme_str(), Some("http" | "https"));
    let names_nobody = address.authority().is_some_and(|authority| !authority.as_str().contains('@') && !authority.host().is_empty());
    let may_be_asked_for = without_the_place.len() <= LONGEST_ADDRESS && is_of_the_web && names_nobody && goes_to_the_usual_port(&address);
    may_be_asked_for.then_some(address).ok_or(NotRead::NotAnAddress)
}

/// Web pages are served on one port for each of the two ways of asking. Anything else is some other service.
fn goes_to_the_usual_port(address: &Uri) -> bool {
    matches!((address.scheme_str(), address.port_u16()), (_, None) | (Some("http"), Some(80)) | (Some("https"), Some(443)))
}

fn is_on_the_open_web(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_an_open_v4(address),
        IpAddr::V6(address) => address.to_ipv4_mapped().map_or_else(|| is_an_open_v6(address), is_an_open_v4),
    }
}

fn is_an_open_v4(address: Ipv4Addr) -> bool {
    let [first, second, third, _] = address.octets();
    let is_kept_for_something_else = matches!((first, second, third), (0, _, _) | (100, 64..=127, _) | (192, 0, 0) | (198, 18..=19, _) | (240..=255, _, _));
    let is_somewhere_near = address.is_private() || address.is_loopback() || address.is_link_local();
    !(is_somewhere_near || is_kept_for_something_else || address.is_multicast() || address.is_documentation())
}

/// The open web's own addresses all start with the same three bits. A few stretches among them carry an
/// older kind of address inside, or are kept for examples, and are left out.
fn is_an_open_v6(address: Ipv6Addr) -> bool {
    let [first, second, ..] = address.segments();
    let is_a_world_wide_address = first & 0xe000 == 0x2000;
    let carries_another_address_or_is_an_example = first == 0x2002 || (first == 0x2001 && matches!(second, 0x0000 | 0x0db8));
    is_a_world_wide_address && !carries_another_address_or_is_an_example
}

fn is_words(kind: &str) -> bool {
    kind.is_empty() || kind.starts_with("text/") || WORDS_BY_ANOTHER_NAME.contains(&kind) || ENDINGS_OF_WORDS.iter().any(|ending| kind.ends_with(ending))
}

fn words_in(reply: &str, kind: &str) -> String {
    if kind.contains("html") { page_words::words_of(reply) } else { reply.trim().to_string() }
}

/// The stretch of the words that starts at the letter `from`.
fn stretch_of(words: &str, from: usize) -> Result<Page, NotRead> {
    let stretch: String = words.chars().skip(from).take(LETTERS_AT_A_TIME).collect();
    if stretch.is_empty() {
        return Err(NotRead::NothingThere);
    }
    let read_to = from + stretch.chars().count();
    let goes_on_from = (words.chars().nth(read_to).is_some()).then_some(read_to);
    Ok(Page { words: stretch, goes_on_from })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::ToSocketAddrs;

    fn is_open(address: &str) -> bool {
        is_on_the_open_web(address.parse().unwrap())
    }

    #[test]
    fn this_computer_its_own_network_and_an_mpc_on_it_are_never_on_the_open_web() {
        for near in ["127.0.0.1", "10.0.0.7", "172.16.4.1", "192.168.1.20", "169.254.3.2", "0.0.0.0", "100.64.0.1", "224.0.0.251", "255.255.255.255", "198.18.0.1"] {
            assert!(!is_open(near), "{near}");
        }
        for near in ["::1", "::", "fe80::1", "fd00::5", "ff02::fb", "::ffff:192.168.1.20", "::ffff:127.0.0.1", "64:ff9b::c0a8:114", "2002:c0a8:114::1", "2001:db8::1", "2001:0:c0a8:114::1"] {
            assert!(!is_open(near), "{near}");
        }
    }

    #[test]
    fn an_address_out_on_the_internet_is_on_the_open_web() {
        for open in ["93.184.215.14", "1.1.1.1", "172.32.0.1", "2606:2800:21f:cb07:6820:80da:af6b:8b2c", "::ffff:93.184.215.14"] {
            assert!(is_open(open), "{open}");
        }
    }

    #[test]
    fn only_a_plain_web_address_may_be_asked_for() {
        for plain in ["https://example.com/manual/delay.html?page=2", "http://example.com", "  https://example.com:443/a#chapter-3  "] {
            assert!(address_of_a_page(plain).is_ok(), "{plain}");
        }
        let too_long = format!("https://example.com/{}", "a".repeat(LONGEST_ADDRESS));
        for odd in ["example.com", "file:///etc/passwd", "ftp://example.com/a", "https://someone:secret@example.com/", "https://example.com:8443/", "http://example.com:22/", "https://", "not an address", too_long.as_str()] {
            assert_eq!(address_of_a_page(odd), Err(NotRead::NotAnAddress), "{odd}");
        }
    }

    #[test]
    fn what_names_a_place_on_the_page_is_never_sent() {
        assert_eq!(address_of_a_page("https://example.com/a#the-notes-i-took").unwrap().to_string(), "https://example.com/a");
    }

    #[test]
    fn a_page_on_this_computer_is_refused_however_its_address_is_written() {
        for near in ["http://127.0.0.1/", "http://localhost/", "http://[::1]/", "http://0.0.0.0/", "http://192.168.1.20/", "http://[::ffff:127.0.0.1]/"] {
            assert_eq!(read(near, 0), Err(NotRead::NotOnTheOpenWeb), "{near}");
        }
    }

    /// Some systems read a bare number as an address, and this one is then this computer. Windows takes it
    /// for a name nobody has. Either way nothing is connected to.
    #[test]
    fn a_bare_number_that_may_stand_for_this_computer_is_never_connected_to() {
        let this_computer_as_a_number = "2130706433";
        let is_read_as_an_address_here = (this_computer_as_a_number, 80).to_socket_addrs().is_ok_and(|mut found| found.next().is_some());

        let refused = read(&format!("http://{this_computer_as_a_number}/"), 0).unwrap_err();

        if is_read_as_an_address_here {
            assert_eq!(refused, NotRead::NotOnTheOpenWeb);
        } else {
            assert!(matches!(refused, NotRead::Unreachable(_)), "{refused:?}");
        }
    }

    #[test]
    fn a_long_page_is_handed_over_a_stretch_at_a_time() {
        let long = "é".repeat(LETTERS_AT_A_TIME + 10);

        let first = stretch_of(&long, 0).unwrap();
        let second = stretch_of(&long, first.goes_on_from.unwrap()).unwrap();

        assert_eq!((first.words.chars().count(), first.goes_on_from), (LETTERS_AT_A_TIME, Some(LETTERS_AT_A_TIME)));
        assert_eq!((second.words.chars().count(), second.goes_on_from), (10, None));
        assert_eq!(stretch_of(&long, LETTERS_AT_A_TIME + 10), Err(NotRead::NothingThere));
        assert_eq!(stretch_of("Short", 0), Ok(Page { words: "Short".into(), goes_on_from: None }));
    }

    #[test]
    fn only_words_are_read_and_html_is_read_as_its_words() {
        assert!(is_words("text/html") && is_words("text/plain") && is_words("application/json") && is_words("application/ld+json") && is_words(""));
        assert!(!is_words("application/zip") && !is_words("image/png") && !is_words("application/octet-stream") && !is_words("audio/wav"));
        assert_eq!(words_in("<p>A <b>page</b></p>", "text/html"), "A page");
        assert_eq!(words_in(" { \"a\": \"<b>\" } ", "application/json"), "{ \"a\": \"<b>\" }");
    }

    /// Goes out to the internet, so it is run by hand.
    #[test]
    #[ignore]
    fn a_real_page_of_the_open_web_is_read_as_its_words() {
        let page = read("https://example.com/", 0).unwrap();

        assert!(page.words.contains("Example Domain") && !page.words.contains('<'), "{}", page.words);
    }
}
