//! A verified byte in an exact HID report and collection.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
pub struct Field {
    pub channel: u64,
    pub report: u8,
    pub length: u8,
    pub offset: u8,
}

impl Field {
    pub fn valid(self) -> bool {
        (2..=128).contains(&self.length) && (1..self.length).contains(&self.offset)
    }

    pub fn level(self, frame: &[u8]) -> Option<u8> {
        (self.valid()
            && frame.len() == usize::from(self.length)
            && frame.first() == Some(&self.report))
        .then(|| frame[usize::from(self.offset)])
        .filter(|level| *level <= 100)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Calibration {
    pub ids: (u16, u16),
    pub field: Field,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Candidate {
    pub field: Field,
    pub value: u8,
}

/// Local, unfinished capture, kept so the user can close the window while charging.
#[derive(Deserialize, Serialize)]
pub struct InitialCapture {
    pub device: String,
    pub reference: u8,
    pub candidates: Vec<Candidate>,
}

impl InitialCapture {
    pub fn load() -> Option<Self> {
        crate::preferences::read_json::<Option<Self>>("hid-calibration-session.json")
            .ok()
            .flatten()
    }

    pub fn save(value: Option<&Self>) -> std::io::Result<()> {
        crate::preferences::write_json("hid-calibration-session.json", &value)
    }
}

pub fn confirm(first: (u8, &[Candidate]), second: (u8, &[Candidate])) -> Option<Field> {
    if first.0.abs_diff(second.0) < 5 || first.0 > 100 || second.0 > 100 {
        return None;
    }
    let mut matching = first.1.iter().filter(|a| {
        a.value == first.0
            && a.field.valid()
            && second
                .1
                .iter()
                .any(|b| b.field == a.field && b.value == second.0)
    });
    let field = matching.next()?.field;
    matching.next().is_none().then_some(field)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmation_rejects_ambiguous_or_unverified_fields() {
        let field = Field {
            channel: 1,
            report: 0,
            length: 3,
            offset: 2,
        };
        let a = Candidate { field, value: 24 };
        let b = Candidate { field, value: 34 };
        assert_eq!(confirm((24, &[a]), (34, &[b])), Some(field));
        assert_eq!(confirm((24, &[a]), (26, &[b])), None);
        let other = Field { offset: 1, ..field };
        assert_eq!(
            confirm(
                (24, &[a, Candidate { field: other, ..a }]),
                (34, &[b, Candidate { field: other, ..b }])
            ),
            None
        );
        assert_eq!(field.level(&[0, 0, 0]), Some(0));
        assert_eq!(field.level(&[1, 0, 20]), None);
        assert_eq!(field.level(&[0, 0, 101]), None);
    }
}
