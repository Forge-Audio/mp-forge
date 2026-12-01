//! Which lines of a text were added and which are gone, set among the lines that stayed.
//!
//! Lines that begin and end both texts alike are set aside first, and the longest run of lines the middles
//! share is found, so what is left over is told as gone and added. Two middles too long to compare line by
//! line are told as wholly gone and wholly added, which is true if not short.

/// How a line of the two texts fared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fared {
    Stayed,
    Added,
    Gone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub fared: Fared,
    pub text: String,
}

/// A stretch of a comparison as it is shown: a line, or a count of lines that stayed and are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    Line(Line),
    LeftOut(usize),
}

/// The most pairs of lines compared one against the other. Beyond it the table would take too much room.
const MOST_PAIRS_COMPARED: usize = 4_000_000;

/// Every line of both texts in the order it reads, each told as stayed, added or gone.
pub fn lines_compared(before: &str, after: &str) -> Vec<Line> {
    let (before, after): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
    let alike_at_the_start = before.iter().zip(&after).take_while(|(one, other)| one == other).count();
    let (before_rest, after_rest) = (&before[alike_at_the_start..], &after[alike_at_the_start..]);
    let alike_at_the_end = before_rest.iter().rev().zip(after_rest.iter().rev()).take_while(|(one, other)| one == other).count();
    let (before_middle, after_middle) = (&before_rest[..before_rest.len() - alike_at_the_end], &after_rest[..after_rest.len() - alike_at_the_end]);
    let stayed = |lines: &[&str]| lines.iter().map(|text| line(Fared::Stayed, text)).collect::<Vec<Line>>();
    let mut compared = stayed(&before[..alike_at_the_start]);
    compared.extend(middles_compared(before_middle, after_middle));
    compared.extend(stayed(&before[before.len() - alike_at_the_end..]));
    compared
}

/// How many lines were added and how many are gone.
pub fn lines_added_and_gone(before: &str, after: &str) -> (usize, usize) {
    let compared = lines_compared(before, after);
    let count_of = |fared: Fared| compared.iter().filter(|line| line.fared == fared).count();
    (count_of(Fared::Added), count_of(Fared::Gone))
}

/// The comparison with only the lines within `near` lines of a change, and a count wherever more than that
/// stayed. Empty for two texts that are alike.
pub fn near_what_changed(compared: &[Line], near: usize) -> Vec<Shown> {
    let changed_at: Vec<usize> = compared.iter().enumerate().filter(|(_, line)| line.fared != Fared::Stayed).map(|(at, _)| at).collect();
    let is_near_a_change = |at: usize| changed_at.iter().any(|changed| changed.abs_diff(at) <= near);
    let mut shown: Vec<Shown> = Vec::new();
    for (at, line) in compared.iter().enumerate().filter(|_| !changed_at.is_empty()) {
        match (is_near_a_change(at), shown.last_mut()) {
            (true, _) => shown.push(Shown::Line(line.clone())),
            (false, Some(Shown::LeftOut(count))) => *count += 1,
            (false, _) => shown.push(Shown::LeftOut(1)),
        }
    }
    shown
}

fn line(fared: Fared, text: &str) -> Line {
    Line { fared, text: text.to_string() }
}

fn middles_compared(before: &[&str], after: &[&str]) -> Vec<Line> {
    if before.len().saturating_mul(after.len()) > MOST_PAIRS_COMPARED {
        return before.iter().map(|text| line(Fared::Gone, text)).chain(after.iter().map(|text| line(Fared::Added, text))).collect();
    }
    walked_through(&shared_from_each_place(before, after), before, after)
}

/// For each place in both texts, how many lines the rest of them share in the same order.
fn shared_from_each_place(before: &[&str], after: &[&str]) -> Vec<Vec<u32>> {
    let mut shared = vec![vec![0u32; after.len() + 1]; before.len() + 1];
    for at_before in (0..before.len()).rev() {
        for at_after in (0..after.len()).rev() {
            shared[at_before][at_after] = if before[at_before] == after[at_after] { shared[at_before + 1][at_after + 1] + 1 } else { shared[at_before + 1][at_after].max(shared[at_before][at_after + 1]) };
        }
    }
    shared
}

/// Reads both texts from the top, keeping to the longest run of shared lines. A line that is gone is told
/// before the lines added in its place.
fn walked_through(shared: &[Vec<u32>], before: &[&str], after: &[&str]) -> Vec<Line> {
    let (mut at_before, mut at_after, mut compared) = (0, 0, Vec::with_capacity(before.len() + after.len()));
    while at_before < before.len() && at_after < after.len() {
        if before[at_before] == after[at_after] {
            compared.push(line(Fared::Stayed, before[at_before]));
            (at_before, at_after) = (at_before + 1, at_after + 1);
        } else if shared[at_before + 1][at_after] >= shared[at_before][at_after + 1] {
            compared.push(line(Fared::Gone, before[at_before]));
            at_before += 1;
        } else {
            compared.push(line(Fared::Added, after[at_after]));
            at_after += 1;
        }
    }
    compared.extend(before[at_before..].iter().map(|text| line(Fared::Gone, text)));
    compared.extend(after[at_after..].iter().map(|text| line(Fared::Added, text)));
    compared
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(compared: &[Line]) -> Vec<String> {
        let mark = |fared: Fared| match fared { Fared::Stayed => ' ', Fared::Added => '+', Fared::Gone => '-' };
        compared.iter().map(|line| format!("{}{}", mark(line.fared), line.text)).collect()
    }

    #[test]
    fn two_texts_alike_have_no_line_added_or_gone() {
        assert_eq!(lines_added_and_gone("one\ntwo\n", "one\ntwo\n"), (0, 0));
        assert!(near_what_changed(&lines_compared("one\ntwo\n", "one\ntwo\n"), 3).is_empty());
    }

    #[test]
    fn a_changed_line_is_told_as_gone_and_then_added_among_the_lines_that_stayed() {
        let compared = lines_compared("float wet = 0.5f;\nfloat dry = 1.0f;\nreturn wet;\n", "float wet = 0.9f;\nfloat dry = 1.0f;\nreturn wet;\n");

        assert_eq!(told(&compared), ["-float wet = 0.5f;", "+float wet = 0.9f;", " float dry = 1.0f;", " return wet;"]);
    }

    #[test]
    fn lines_put_in_and_lines_taken_out_are_each_told_where_they_were() {
        let compared = lines_compared("a\nb\nc\nd\n", "a\nc\nnew\nd\nlast\n");

        assert_eq!(told(&compared), [" a", "-b", " c", "+new", " d", "+last"]);
        assert_eq!(lines_added_and_gone("a\nb\nc\nd\n", "a\nc\nnew\nd\nlast\n"), (2, 1));
    }

    #[test]
    fn a_text_made_from_nothing_is_all_added_and_one_emptied_is_all_gone() {
        assert_eq!(lines_added_and_gone("", "one\ntwo\n"), (2, 0));
        assert_eq!(lines_added_and_gone("one\ntwo\n", ""), (0, 2));
    }

    #[test]
    fn only_the_lines_near_a_change_are_shown_with_a_count_of_what_is_left_out() {
        let before = "1\n2\n3\n4\n5\n6\n7\n8\n9\n";
        let compared = lines_compared(before, &before.replace("5\n", "five\n"));

        let shown = near_what_changed(&compared, 1);

        let as_told: Vec<String> = shown.iter().map(|stretch| match stretch { Shown::Line(line) => told(std::slice::from_ref(line))[0].clone(), Shown::LeftOut(count) => format!("({count})") }).collect();
        assert_eq!(as_told, ["(3)", " 4", "-5", "+five", " 6", "(3)"]);
    }

    #[test]
    fn two_texts_too_long_to_compare_line_by_line_are_told_as_gone_and_added() {
        let numbered = |from: usize| (from..from + 2100).map(|number| number.to_string()).collect::<Vec<_>>().join("\n");

        assert_eq!(lines_added_and_gone(&numbered(0), &numbered(100_000)), (2100, 2100));
    }
}
