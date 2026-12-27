//! Numbers as people read them.

/// About four significant digits, with powers of ten only when needed.
pub fn number(x: f64) -> String {
    let a = x.abs();
    if x == 0.0 {
        "0".into()
    } else if !x.is_finite() {
        "no value".into()
    } else if !(1e-3..1e5).contains(&a) {
        let mut power = fs_core::math::log10_floor(a);
        let mut lead = format!("{:.2}", x / fs_core::math::pow(10.0, power as f64));
        if lead.trim_start_matches('-').starts_with("10") {
            power += 1;
            lead = format!("{:.2}", x / fs_core::math::pow(10.0, power as f64));
        }
        format!("{} × 10{}", lead.replace('-', "−"), raised(power))
    } else {
        let digits = (3 - fs_core::math::log10_floor(a)).clamp(0, 6) as usize;
        let text = format!("{x:.digits$}");
        let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
        text.replace('-', "−")
    }
}

pub fn raised(n: i32) -> String {
    let digit = |c| match c {
        '-' => '⁻',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        c => char::from_u32('⁰' as u32 + c as u32 - '0' as u32).unwrap(),
    };
    n.to_string().chars().map(digit).collect()
}

pub fn quantity(x: f64, unit: &str) -> String {
    format!("{} {unit}", number(x))
}

pub fn time(t: f64) -> String {
    match time_unit(t) {
        (_, "s") => format!("{t:.3} s").replace('-', "−"),
        (size, unit) => quantity(t / size, unit),
    }
}

/// The unit that suits a time: how many seconds it is, and its name.
pub fn time_unit(t: f64) -> (f64, &'static str) {
    match t.abs() {
        a if a >= 3.156e7 => (3.155_76e7, "years"),
        a if a >= 2.0 * 86400.0 => (86400.0, "days"),
        a if a >= 7200.0 => (3600.0, "h"),
        a if a >= 1e-3 || a == 0.0 => (1.0, "s"),
        a if a >= 1e-6 => (1e-6, "µs"),
        a if a >= 1e-10 => (1e-9, "ns"),
        a if a >= 1e-12 => (1e-12, "ps"),
        _ => (1e-15, "fs"),
    }
}

/// For number fields: egui's own format, without the sign of "-0.00", and with a
/// power of ten where that is shorter, as between planets.
pub fn field(v: f64, decimals: std::ops::RangeInclusive<usize>) -> String {
    if v.abs() >= 1e7 {
        return number(v);
    }
    let text = eframe::egui::emath::format_with_decimals_in_range(v, decimals);
    match text.strip_prefix(['-', '−']) {
        Some(rest) if rest.chars().all(|c| matches!(c, '0' | '.')) => rest.to_owned(),
        _ => text,
    }
}

/// A field for a number, written as `field` does.
pub fn drag(v: &mut f64) -> eframe::egui::DragValue<'_> {
    let was = *v;
    // Looking at a rounded number and leaving it again must not round it.
    let kept = move |text: &str| (was.abs() >= 1e7 && number(was) == text).then_some(was);
    eframe::egui::DragValue::new(v)
        .custom_formatter(field)
        .custom_parser(move |text| kept(text.trim()).or_else(|| read(text)))
}

/// What a person typed: `1.5e11`, or `1.5 × 10¹¹` as it is shown.
fn read(text: &str) -> Option<f64> {
    let plain = |c| match c {
        '−' | '⁻' => '-',
        '¹' => '1',
        '²' => '2',
        '³' => '3',
        '⁰'..='⁹' => char::from(b'0' + (c as u32 - '⁰' as u32) as u8),
        c => c,
    };
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let text: String = text.replace("×10", "e").chars().map(plain).collect();
    text.parse().ok().filter(|v: &f64| v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_well() {
        assert_eq!(number(9.8), "9.8");
        assert_eq!(number(-0.25), "−0.25");
        assert_eq!(number(5.9722e24), "5.97 × 10²⁴");
        assert_eq!(number(9.999e-10), "1.00 × 10⁻⁹");
        assert_eq!(number(1234.5678), "1235");
    }

    #[test]
    fn what_is_shown_can_be_typed() {
        assert_eq!(field(1.495_978_707e11, 0..=3), "1.50 × 10¹¹");
        for (text, v) in [("1.50 × 10¹¹", 1.5e11), ("−2 × 10⁻⁴", -2e-4), (" 3.25", 3.25), ("6e24", 6e24)]
        {
            let found = read(text).unwrap();
            assert!((found / v - 1.0).abs() < 1e-12, "{text}: {found}");
        }
        assert_eq!(read("heavy"), None);
    }
}
