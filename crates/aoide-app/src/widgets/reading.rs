//! A name's reading in Latin letters and its English ("Ao no Sumika · Where
//! Our Blue Is"), from Melete, in a quieter, smaller line under the name;
//! and an artist's beside their name where a row names them.

use iced::Element;

use crate::ellipsis::ellipsis;
use crate::theme;

/// The reading under a name, at `size`, shortened with "…" to fit; nothing
/// for a name without one.
pub fn reading_line<'a, M: 'a>(line: Option<&'a str>, size: f32) -> Option<Element<'a, M>> {
    line.map(|line| {
        ellipsis(line)
            .size(size)
            .color(|t| Some(theme::secondary(t)))
            .into()
    })
}

/// A name with its reading beside it: "空の音 · Sora no Oto".
pub fn with_reading(name: &str, reading: Option<&str>) -> String {
    match reading {
        Some(reading) if !name.is_empty() => format!("{name} \u{b7} {reading}"),
        _ => name.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_goes_beside_a_name_that_is_there() {
        assert_eq!(
            with_reading("空の音", Some("Sora no Oto")),
            "空の音 \u{b7} Sora no Oto"
        );
        assert_eq!(with_reading("Mara Vey", None), "Mara Vey");
        assert_eq!(with_reading("", Some("Sora no Oto")), "");
    }
}
