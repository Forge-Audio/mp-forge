//! The words of a web page, without what a browser needs to draw it.
//!
//! A page arrives as HTML. The AI is handed only what a person would read: no scripts, no styles, no tags.
//! What stood on lines of its own on the page stands on lines of its own here, and an example of code keeps
//! its lines.

/// What a browser runs or draws from and nobody reads.
const NOT_FOR_READING: [&str; 5] = ["script", "style", "noscript", "svg", "template"];
const STARTS_A_NEW_LINE: [&str; 24] = [
    "p", "div", "br", "li", "tr", "h1", "h2", "h3", "h4", "h5", "h6", "section", "article", "header", "footer", "table", "ul", "ol", "pre", "blockquote", "title", "dt", "dd", "hr",
];
/// Cells of a table stand side by side, so a gap is all that parts them.
const PARTS_WORDS: [&str; 2] = ["td", "th"];
/// Where a page shows text line for line as it was typed, which is how it shows code.
const KEEPS_ITS_LINES: &str = "pre";
const OPENS_A_COMMENT: &str = "<!--";
const CLOSES_A_COMMENT: &str = "-->";
/// How a line such as `<!doctype html>` or `<?xml ?>` goes on after its `<`.
const SAYS_WHAT_KIND_OF_PAGE_IT_IS: [char; 2] = ['!', '?'];
const MARKS_WITH_A_NAME: [(&str, char); 7] = [("amp", '&'), ("lt", '<'), ("gt", '>'), ("quot", '"'), ("apos", '\''), ("nbsp", ' '), ("mdash", '—')];
const LONGEST_MARK: usize = 10;

/// The words a person would read on this page.
pub fn words_of(html: &str) -> String {
    tidied(&with_marks_read(&without_tags(html)))
}

fn without_tags(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut words = String::new();
    let (mut read_to, mut keeps_its_lines) = (0, false);
    while let Some(opens) = lower[read_to..].find('<').map(|found| read_to + found) {
        words.push_str(&as_a_browser_breaks_it(&html[read_to..opens], keeps_its_lines));
        let tag = Tag::opening_at(&lower[opens..]);
        words.push_str(tag.stands_for());
        keeps_its_lines = if tag.name == KEEPS_ITS_LINES { !tag.is_closing } else { keeps_its_lines };
        read_to = opens + tag.reaches;
    }
    words.push_str(&as_a_browser_breaks_it(&html[read_to..], keeps_its_lines));
    words
}

/// A browser runs the lines of a page's text together, except where the page says to keep them.
fn as_a_browser_breaks_it(text: &str, keeps_its_lines: bool) -> String {
    if keeps_its_lines { text.to_string() } else { text.replace(['\n', '\r'], " ") }
}

/// A tag, a comment, or a whole stretch nobody reads, and how many letters of the page it takes up.
struct Tag<'a> {
    name: &'a str,
    reaches: usize,
    is_closing: bool,
}

impl<'a> Tag<'a> {
    /// What opens at the start of `page`, which is in small letters and starts with `<`.
    fn opening_at(page: &'a str) -> Tag<'a> {
        if page.starts_with(OPENS_A_COMMENT) {
            return Tag { name: "", reaches: reach_past(page, CLOSES_A_COMMENT), is_closing: false };
        }
        if page[1..].starts_with(SAYS_WHAT_KIND_OF_PAGE_IT_IS) {
            return Tag { name: "", reaches: reach_past(page, ">"), is_closing: false };
        }
        let is_closing = page[1..].starts_with('/');
        let named_from = if is_closing { 2 } else { 1 };
        let name_ends = page[named_from..].find(|letter: char| !letter.is_ascii_alphanumeric()).map_or(page.len(), |found| named_from + found);
        let name = &page[named_from..name_ends];
        if name.is_empty() {
            return Tag { name: "<", reaches: 1, is_closing: false };
        }
        let is_never_read = !is_closing && NOT_FOR_READING.contains(&name);
        Tag { name, reaches: if is_never_read { reach_past_all_of(page, name) } else { reach_past(page, ">") }, is_closing }
    }

    /// What is left on the page in place of the tag.
    fn stands_for(&self) -> &'static str {
        match self.name {
            "<" => "<",
            name if STARTS_A_NEW_LINE.contains(&name) => "\n",
            name if PARTS_WORDS.contains(&name) => " ",
            _ => "",
        }
    }
}

/// How far into `page` the first `ending` reaches. All of the page when there is none.
fn reach_past(page: &str, ending: &str) -> usize {
    page.find(ending).map_or(page.len(), |found| found + ending.len())
}

/// How far a stretch nobody reads goes: to the end of its closing tag, or of the page when it never closes.
fn reach_past_all_of(page: &str, name: &str) -> usize {
    let closing = format!("</{name}");
    let Some(closes_at) = page.find(&closing).map(|found| found + closing.len()) else { return page.len() };
    closes_at + reach_past(&page[closes_at..], ">")
}

/// Turns the marks a page spells out, such as `&amp;` and `&#39;`, back into the letters they stand for.
fn with_marks_read(words: &str) -> String {
    let mut read = String::new();
    let mut rest = words;
    while let Some(starts) = rest.find('&') {
        read.push_str(&rest[..starts]);
        rest = &rest[starts..];
        let (letter, taken) = mark_at(rest).unwrap_or(('&', 1));
        read.push(letter);
        rest = &rest[taken..];
    }
    read + rest
}

/// The letter a mark at the start of `words` stands for, and how many letters the mark takes up.
fn mark_at(words: &str) -> Option<(char, usize)> {
    let ends = words.char_indices().take(LONGEST_MARK).find(|(_, letter)| *letter == ';')?.0;
    let spelled = &words[1..ends];
    let letter = match spelled.strip_prefix('#') {
        Some(number) => letter_numbered(number)?,
        None => MARKS_WITH_A_NAME.iter().find(|(name, _)| *name == spelled)?.1,
    };
    Some((letter, ends + 1))
}

fn letter_numbered(number: &str) -> Option<char> {
    let code = match number.strip_prefix(['x', 'X']) {
        Some(in_sixteens) => u32::from_str_radix(in_sixteens, 16).ok()?,
        None => number.parse().ok()?,
    };
    char::from_u32(code).filter(|letter| !letter.is_control())
}

/// One gap between words, and no empty lines.
fn tidied(words: &str) -> String {
    let lines = words.lines().map(|line| line.split_whitespace().collect::<Vec<&str>>().join(" "));
    lines.filter(|line| !line.is_empty()).collect::<Vec<String>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_read_as_its_words_on_the_lines_they_stood_on() {
        let page = "<!DOCTYPE html>\n<html><head><title>Tape Delay</title></head><body><h1>How a tape delay works</h1><p>The tape <b>loops</b> past\n   three heads.</p><ul><li>Record</li><li>Play</li></ul></body></html>";

        assert_eq!(words_of(page), "Tape Delay\nHow a tape delay works\nThe tape loops past three heads.\nRecord\nPlay");
    }

    #[test]
    fn what_a_browser_runs_or_draws_from_is_left_out() {
        let page = "<p>Before</p><SCRIPT type=\"text/javascript\">if (a < b) { steal(); }</SCRIPT><style>p { color: red }</style><!-- a note <p>hidden</p> --><p>After</p>";

        assert_eq!(words_of(page), "Before\nAfter");
    }

    #[test]
    fn marks_a_page_spells_out_are_read_as_their_letters() {
        assert_eq!(words_of("<p>Rock &amp; roll &lt;3 &#39;n&#x27; R&B; 5 &notamark; 6</p>"), "Rock & roll <3 'n' R&B; 5 &notamark; 6");
    }

    #[test]
    fn the_cells_of_a_table_are_parted_and_its_rows_stand_on_lines() {
        assert_eq!(words_of("<table><tr><td>Time</td><td>250 ms</td></tr><tr><td>Mix</td><td>40 %</td></tr></table>"), "Time 250 ms\nMix 40 %");
    }

    #[test]
    fn an_example_of_code_keeps_its_lines() {
        let page = "<p>Like\nthis:</p><pre><code>float y = x * gain;\n  return y;</code></pre><p>Then\nplay.</p>";

        assert_eq!(words_of(page), "Like this:\nfloat y = x * gain;\nreturn y;\nThen play.");
    }

    #[test]
    fn a_page_that_breaks_off_or_is_not_html_is_still_read() {
        assert_eq!(words_of("Plain words, 3 < 5"), "Plain words, 3 < 5");
        assert_eq!(words_of("<p>Cut off <script>never closed"), "Cut off");
        assert_eq!(words_of("<p>Cut off <!-- never closed"), "Cut off");
        assert_eq!(words_of("<p>Ends in a tag <b"), "Ends in a tag");
    }
}
