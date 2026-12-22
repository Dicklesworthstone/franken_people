use crate::{Build, Error, Legs, MAX_DESCRIPTION_BYTES, Request, Result, Sex};

fn invalid(reason: &str) -> Error {
    Error::new(
        "invalid_description",
        reason,
        "Include age, sex, height and mass with units. Try \"34y man 5ft 11in 185lb\" or \"3.5y girl 37.5lb normal height\".",
    )
}

fn once<T>(slot: &mut Option<T>, value: T, field: &str) -> Result<()> {
    if slot.is_some() {
        return Err(invalid(&format!("Multiple values for {field}")));
    }
    *slot = Some(value);
    Ok(())
}

fn tokens(text: &str) -> Result<Vec<String>> {
    if text.len() > MAX_DESCRIPTION_BYTES {
        return Err(invalid("Description exceeds 2048 bytes"));
    }
    let mut result = Vec::new();
    let mut word = String::new();
    let mut numeric = false;
    let push = |word: &mut String, items: &mut Vec<String>| {
        if !word.is_empty() {
            items.push(std::mem::take(word));
        }
    };
    let normalized = text
        .trim()
        .trim_end_matches('.')
        .to_ascii_lowercase()
        .replace(['’', '′'], "'")
        .replace(['”', '″'], "\"")
        .replace("-year-old", " year old")
        .replace("-month-old", " month old")
        .replace("long-legged", "long legs")
        .replace("short-legged", "short legs");
    for c in normalized.chars() {
        let digit = c.is_ascii_digit() || c == '.';
        if c.is_ascii_alphabetic() || digit {
            if digit != numeric {
                push(&mut word, &mut result);
            }
            numeric = digit;
            word.push(c);
        } else {
            push(&mut word, &mut result);
            if matches!(c, '\'' | '"' | '%') {
                result.push(c.to_string());
            } else if !c.is_whitespace() && c != ',' {
                return Err(invalid("Unsupported punctuation or signed value"));
            }
        }
    }
    push(&mut word, &mut result);
    Ok(result)
}

fn number(s: &str) -> Result<f64> {
    s.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n >= 0.)
        .ok_or_else(|| invalid("Expected a finite unsigned number"))
}

/// Parse common English subject descriptions. All tokens must belong to the grammar.
/// Quantities require explicit units. No geolocation, inference from names or network use.
pub fn parse(text: &str) -> Result<Request> {
    parse_with_units(text).map(|(r, _)| r)
}

/// The literal units are provenance, never part of a normalized person's identity.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Units {
    pub age: String,
    pub mass: String,
    pub height: Option<String>,
}
/// Parse separately labelled flags without allowing a value to supply other fields.
pub fn measurements(age: f64, sex: &str, height: &str, weight: &str) -> Result<(Request, Units)> {
    let w = tokens(weight)?;
    if w.len() != 2
        || number(&w[0]).is_err()
        || !matches!(
            w[1].as_str(),
            "kg" | "kilogram" | "kilograms" | "lb" | "lbs" | "pound" | "pounds"
        )
    {
        return Err(invalid("Expected one weight, e.g. --weight 185lb"));
    }
    let h = tokens(height)?;
    if !height.is_empty() {
        let literal = matches!(h.as_slice(), [a,b] if matches!(a.as_str(), "normal"|"average"|"typical"|"median") && b=="height");
        let unit = |s: &str| {
            matches!(
                s,
                "m" | "cm"
                    | "mm"
                    | "meter"
                    | "metre"
                    | "meters"
                    | "metres"
                    | "in"
                    | "inch"
                    | "inches"
                    | "\""
                    | "'"
                    | "ft"
                    | "feet"
                    | "foot"
            )
        };
        let height_only = (2..=4).contains(&h.len())
            && number(&h[0]).is_ok()
            && unit(&h[1])
            && (h.len() == 2
                || (matches!(h[1].as_str(), "'" | "ft" | "feet" | "foot")
                    && number(&h[2]).is_ok()
                    && (h.len() == 3 || matches!(h[3].as_str(), "in" | "inch" | "inches" | "\""))));
        if !literal && !height_only {
            return Err(invalid("Expected one height, e.g. --height 1.8m"));
        }
    }
    if !matches!(sex, "male" | "female" | "man" | "woman" | "boy" | "girl") {
        return Err(invalid("Expected male, female, man, woman, boy or girl"));
    }
    parse_with_units(&format!("{age} years {sex} {height} {weight}"))
}

pub fn parse_with_units(text: &str) -> Result<(Request, Units)> {
    let words = tokens(text)?;
    let word = |idx: usize| words.get(idx).map_or("", String::as_str);
    let (mut age, mut sex, mut height, mut mass, mut fat, mut legs) =
        (None, None, None, None, None, None);
    let mut age_class = None;
    let mut muscularity = None;
    let mut face = None;
    let mut i = 0;
    while i < words.len() {
        let token = word(i);
        let next = word(i + 1);
        match token {
            "a" | "an" | "and" | "with" | "old" | "aged" | "weighing" | "weighs" | "weight"
            | "height" | "tall" | "of" | "age" => {
                i += 1;
            }
            "face" => {
                let seed = next
                    .parse()
                    .map_err(|_| invalid("Give the face a whole number, such as face 7"))?;
                once(&mut face, seed, "face")?;
                i += 2;
            }
            "muscular" => {
                once(&mut muscularity, 1., "muscularity")?;
                i += 1 + usize::from(next == "build");
            }
            "man" | "woman" | "boy" | "girl" | "male" | "female" => {
                let s = if matches!(token, "male" | "man" | "boy") {
                    Sex::Male
                } else {
                    Sex::Female
                };
                once(&mut sex, s, "sex")?;
                if !matches!(token, "male" | "female") {
                    age_class = Some(matches!(token, "boy" | "girl"));
                }
                i += 1;
            }
            "normal" | "median" | "average" | "typical" if next == "height" => {
                once(&mut height, None, "height")?;
                i += 2;
            }
            "long" | "average" | "short" if next == "legs" => {
                let preset = match token {
                    "long" => Legs::Long,
                    "short" => Legs::Short,
                    _ => Legs::Average,
                };
                once(&mut legs, preset, "legs")?;
                i += 2;
            }
            _ => {
                let n = number(token)
                    .map_err(|_| invalid(&format!("Unexpected word at token {}", i + 1)))?;
                i += 2;
                match next {
                    "y" | "yr" | "yrs" | "year" | "years" => once(&mut age, n, "age")?,
                    "mo" | "month" | "months" => once(&mut age, n / 12., "age")?,
                    "lb" | "lbs" | "pound" | "pounds" => {
                        once(&mut mass, n * 0.453_592_37, "weight")?
                    }
                    "kg" | "kilogram" | "kilograms" => once(&mut mass, n, "weight")?,
                    "m" | "meter" | "meters" | "metre" | "metres" => {
                        once(&mut height, Some(n), "height")?
                    }
                    "cm" => once(&mut height, Some(n / 100.), "height")?,
                    "mm" => once(&mut height, Some(n / 1000.), "height")?,
                    "in" | "inches" | "inch" | "\"" => {
                        once(&mut height, Some(n * 0.0254), "height")?
                    }
                    "'" | "ft" | "feet" | "foot" => {
                        let mut inches = 0.;
                        let has_inch_unit = matches!(word(i + 1), "\"" | "in" | "inch" | "inches");
                        if let Ok(x) = number(word(i))
                            && (has_inch_unit
                                || !matches!(
                                    word(i + 1),
                                    "lb" | "lbs"
                                        | "kg"
                                        | "pounds"
                                        | "pound"
                                        | "kilogram"
                                        | "kilograms"
                                        | "%"
                                        | "percent"
                                        | "yrs"
                                        | "years"
                                        | "y"
                                        | "months"
                                ))
                        {
                            if n.fract() != 0. || x >= 12. {
                                return Err(invalid("Use whole feet and fewer than 12 inches"));
                            }
                            inches = x;
                            i += 1 + usize::from(has_inch_unit);
                        }
                        once(&mut height, Some((12. * n + inches) * 0.0254), "height")?;
                    }
                    "%" | "percent" => {
                        if word(i) == "body" {
                            i += 1;
                        }
                        if word(i) != "fat" {
                            return Err(invalid("Name the percentage, e.g. 12% body fat"));
                        }
                        i += 1;
                        once(&mut fat, n, "body fat")?;
                    }
                    _ => return Err(invalid("Missing or unsupported unit after a number")),
                }
            }
        }
    }
    let age_years = age.ok_or_else(|| invalid("Missing age in years or months"))?;
    if age_class.is_some_and(|child| child != (age_years < 18.)) {
        return Err(invalid(
            "The age conflicts with the description. Use male or female with a numeric age",
        ));
    }
    let request = Request {
        sex: sex.ok_or_else(|| invalid("Missing model sex"))?,
        age_years,
        height_m: height.flatten(),
        mass_kg: mass.ok_or_else(|| invalid("Missing mass in kg or lb"))?,
        body_fat_percent: fat,
        legs: legs.unwrap_or_default(),
        muscularity,
        build: Build::default(),
        face: face.unwrap_or_default(),
    };
    let find = |set: &[&str]| words.iter().find(|w| set.contains(&w.as_str())).cloned();
    let units = Units {
        age: find(&["y", "yr", "yrs", "year", "years", "mo", "month", "months"])
            .unwrap_or_default(),
        mass: find(&[
            "kg",
            "kilogram",
            "kilograms",
            "lb",
            "lbs",
            "pound",
            "pounds",
        ])
        .unwrap_or_default(),
        height: find(&[
            "m", "meter", "meters", "metre", "metres", "cm", "mm", "in", "inch", "inches", "\"",
            "'", "ft", "foot", "feet",
        ])
        .map(|s| match s.as_str() {
            "'" | "ft" | "foot" | "feet" => "ft_in".to_owned(),
            _ => s,
        }),
    };
    Ok((request.resolve()?.request, units))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_ADULT, EXAMPLE_CHILD, HeightSource};
    #[test]
    fn owner_examples() {
        let a = parse(EXAMPLE_ADULT).unwrap().resolve().unwrap();
        let (_, units) = parse_with_units(EXAMPLE_ADULT).unwrap();
        assert_eq!(units.mass, "pounds");
        assert_eq!(units.height.as_deref(), Some("ft_in"));
        assert_eq!(a.height_m, 1.8034);
        assert_eq!(a.request.mass_kg, 83.91458845);
        assert_eq!(a.request.legs, Legs::Long);
        assert_eq!(a.request.body_fat_percent, Some(12.));
        assert_eq!(
            a,
            parse("34y man 5ft 11 185lb 12% fat long legs")
                .unwrap()
                .resolve()
                .unwrap()
        );
        assert_eq!(
            parse("3.5y girl 37.5lb typical height").unwrap(),
            parse(EXAMPLE_CHILD).unwrap()
        );
        assert_eq!(
            a,
            parse("34-year-old man 180.34cm 83.91458845kg 12 percent fat long legs")
                .unwrap()
                .resolve()
                .unwrap()
        );
        let b = parse(EXAMPLE_CHILD).unwrap().resolve().unwrap();
        assert_eq!(b.request.mass_kg, 17.009713875);
        assert_eq!(b.height_m, 0.990448);
        assert_eq!(b.height_source, HeightSource::WhoMedian24To60Months);
        assert_eq!(
            b,
            parse("42 months female 37.5lb").unwrap().resolve().unwrap()
        );
        assert_eq!(
            parse("42 months girl 17 kg 1.02 m").unwrap().height_m,
            Some(1.02)
        );
    }
    #[test]
    fn muscular_build_is_an_explicit_control() {
        let a = parse(crate::EXAMPLE_MUSCULAR).unwrap();
        let b = parse("29 years male 1.88m 107kg with 9% fat and a muscular build").unwrap();
        assert_eq!(a, b);
        assert_eq!(a.muscularity, Some(1.));
        assert_eq!(a.body_fat_percent, Some(9.));
        assert!(parse("muscular 27y woman 180cm 83kg muscular build").is_err());
        assert_eq!(
            parse("27y woman 180cm 83kg muscular")
                .unwrap()
                .body_fat_percent,
            None
        );
        assert_eq!(
            parse("29y man 188cm 107kg 9% fat").unwrap().muscularity,
            None
        );
    }

    #[test]
    fn a_face_is_a_whole_number_and_the_average_keeps_its_identity() {
        let id = |text| parse(text).unwrap().resolve().unwrap().id;
        let plain = id("28y man 178cm 78kg");
        assert_eq!(plain, id("28y man 178cm 78kg face 0"));
        assert_eq!(parse("28y man 178cm 78kg, face 7").unwrap().face, 7);
        assert_ne!(plain, id("28y man 178cm 78kg face 7"));
        for bad in [
            "face",
            "face 1.5",
            "face 7 face 8",
            "face 5000000000",
            "face kg",
        ] {
            assert!(
                parse(&format!("28y man 178cm 78kg {bad}")).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn refuse_ambiguous() {
        for bad in [
            "34 man 6ft 185lb",
            "34 years man 6ft",
            "34 years woman 66in 70kg 80kg",
            "3y girl NaNkg",
            "3y girl 10kg -5cm",
            "3y girl 0kg",
            "3y girl 5'12 37lb",
            "3y girl 16kg blue",
            "3y girl boy 16kg",
            "3y girl 16kg normal height 95cm",
            "3y woman 16kg",
            "13y boy 35kg average height",
            "a 25y male at 6'3 150lb",
            "3 year old boy, 17kg, 12%",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        assert!(parse(&"a".repeat(MAX_DESCRIPTION_BYTES + 1)).is_err());
    }
    #[test]
    fn flags_are_not_free_text() {
        assert!(measurements(34., "male", "84kg", "180cm").is_err());
        assert!(measurements(34., "male", "", "180cm 84kg").is_err());
        assert!(measurements(34., "male", "180cm", "84kg average legs").is_err());
        assert!(measurements(34., "male", "180cm ", "84 kg").is_ok());
        assert!(measurements(3.5, "girl", "", "37.5 pounds").is_ok());
        assert!(measurements(34., "male", "5ft 11in", "185lb").is_ok());
    }
    #[test]
    fn json_forbids_unknowns_and_bad_numbers() {
        let mut a = parse("45y man 6ft 1in 180lb").unwrap();
        assert_eq!(a.height_m, Some(1.8542));
        let mut v = serde_json::to_value(&a).unwrap();
        v["mood"] = true.into();
        assert!(serde_json::from_value::<Request>(v).is_err());
        a.build.waist = f64::NAN;
        assert!(a.resolve().is_err());
    }
}
