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
    let a = t.abs();
    match a {
        _ if a >= 3.156e7 => quantity(t / 3.155_76e7, "years"),
        _ if a >= 2.0 * 86400.0 => quantity(t / 86400.0, "days"),
        _ if a >= 7200.0 => quantity(t / 3600.0, "h"),
        _ if a >= 1e-3 || a == 0.0 => format!("{t:.3} s").replace('-', "−"),
        _ if a >= 1e-6 => quantity(t * 1e6, "µs"),
        _ if a >= 1e-10 => quantity(t * 1e9, "ns"),
        _ if a >= 1e-12 => quantity(t * 1e12, "ps"),
        _ => quantity(t * 1e15, "fs"),
    }
}

/// For number fields: egui's own format, without the sign of "-0.00".
pub fn field(v: f64, decimals: std::ops::RangeInclusive<usize>) -> String {
    let text = eframe::egui::emath::format_with_decimals_in_range(v, decimals);
    match text.strip_prefix(['-', '−']) {
        Some(rest) if rest.chars().all(|c| matches!(c, '0' | '.')) => rest.to_owned(),
        _ => text,
    }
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
}
