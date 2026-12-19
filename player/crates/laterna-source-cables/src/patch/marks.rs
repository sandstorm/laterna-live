//! Marks in an op title or a uniform's comment: "range 0 2", "colour", "hidden".


/// What a uniform's comment or a variable op's title says about its control.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Marks {
    pub(super) range: Option<(f64, f64)>,
    pub(super) hidden: bool,
    pub(super) color: bool,
}

/// "range <min> <max>", "hidden", "color" anywhere in a text.
pub(super) fn parse_marks(text: &str) -> Marks {
    let text = text.to_lowercase();
    let mut words = text.split_whitespace();
    let mut m = Marks::default();
    while let Some(w) = words.next() {
        match w {
            "range" => {
                let a = words.next().and_then(|x| x.parse().ok());
                let b = words.next().and_then(|x| x.parse().ok());
                m.range = a.zip(b);
            }
            "hidden" => m.hidden = true,
            "color" | "colour" => m.color = true,
            _ => {}
        }
    }
    m
}
