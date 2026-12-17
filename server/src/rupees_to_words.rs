/// Converts an Indian Rupee amount (e.g., 125430.50) into formal Indian accounting words.
/// Example: `125430.50` -> `"Rupees One Lakh Twenty-Five Thousand Four Hundred Thirty and Fifty Paise Only"`
pub fn rupees_to_words(amount: f64) -> String {
    if !amount.is_finite() {
        return "Rupees Zero Only".to_string();
    }
    let is_negative = amount < 0.0;
    let total_paise = (amount.abs() * 100.0).round() as u64;
    let rupees = total_paise / 100;
    let paise = total_paise % 100;

    let mut parts = Vec::new();
    if is_negative {
        parts.push("Minus".to_string());
    }
    parts.push("Rupees".to_string());

    if rupees == 0 {
        parts.push("Zero".to_string());
    } else {
        parts.push(integer_to_indian_words(rupees));
    }

    if paise > 0 {
        parts.push("and".to_string());
        parts.push(integer_to_indian_words(paise));
        parts.push("Paise".to_string());
    }

    parts.push("Only".to_string());
    parts.join(" ")
}

fn integer_to_indian_words(mut n: u64) -> String {
    if n == 0 {
        return "Zero".to_string();
    }

    let mut segments: Vec<String> = Vec::new();

    // Crore (10^7) - supports arbitrarily large values recursively
    let crore = n / 10_000_000;
    if crore > 0 {
        segments.push(format!("{} Crore", integer_to_indian_words(crore)));
        n %= 10_000_000;
    }

    // Lakh (10^5)
    let lakh = n / 100_000;
    if lakh > 0 {
        segments.push(format!("{} Lakh", below_thousand(lakh)));
        n %= 100_000;
    }

    // Thousand (10^3)
    let thousand = n / 1_000;
    if thousand > 0 {
        segments.push(format!("{} Thousand", below_thousand(thousand)));
        n %= 1_000;
    }

    if n > 0 {
        segments.push(below_thousand(n));
    }

    segments.join(" ")
}

fn below_thousand(n: u64) -> String {
    const ONES: [&str; 20] = [
        "",
        "One",
        "Two",
        "Three",
        "Four",
        "Five",
        "Six",
        "Seven",
        "Eight",
        "Nine",
        "Ten",
        "Eleven",
        "Twelve",
        "Thirteen",
        "Fourteen",
        "Fifteen",
        "Sixteen",
        "Seventeen",
        "Eighteen",
        "Nineteen",
    ];
    const TENS: [&str; 10] = [
        "", "", "Twenty", "Thirty", "Forty", "Fifty", "Sixty", "Seventy", "Eighty", "Ninety",
    ];

    let mut out = Vec::new();
    let hundreds = n / 100;
    let rem = n % 100;

    if hundreds > 0 {
        out.push(format!("{} Hundred", ONES[hundreds as usize]));
    }
    if rem > 0 {
        if rem < 20 {
            out.push(ONES[rem as usize].to_string());
        } else {
            let t = TENS[(rem / 10) as usize];
            let o = ONES[(rem % 10) as usize];
            if o.is_empty() {
                out.push(t.to_string());
            } else {
                out.push(format!("{}-{}", t, o));
            }
        }
    }
    out.join(" ")
}

/// Formats a numeric rupee amount using Indian comma grouping (e.g., 12,34,567.00).
pub fn format_inr(amount: f64) -> String {
    let negative = amount < 0.0;
    let abs_val = amount.abs();
    let formatted = format!("{:.2}", abs_val);
    let mut parts = formatted.split('.');
    let int_part = parts.next().unwrap_or("0");
    let dec_part = parts.next().unwrap_or("00");

    let grouped = if int_part.len() <= 3 {
        int_part.to_string()
    } else {
        let split_at = int_part.len() - 3;
        let last_three = &int_part[split_at..];
        let prefix = &int_part[..split_at];

        let mut rev_chunks: Vec<String> = Vec::new();
        let chars: Vec<char> = prefix.chars().collect();
        let mut idx = chars.len();
        while idx > 0 {
            let start = idx.saturating_sub(2);
            let chunk: String = chars[start..idx].iter().collect();
            rev_chunks.push(chunk);
            idx = start;
        }
        rev_chunks.reverse();
        format!("{},{}", rev_chunks.join(","), last_three)
    };

    if negative {
        format!("-₹ {}.{}", grouped, dec_part)
    } else {
        format!("₹ {}.{}", grouped, dec_part)
    }
}

/// Formats a numeric rupee amount with Indian comma grouping and no space after `₹` (e.g., `₹42,00,000.00`).
pub fn format_inr_compact(amount: f64) -> String {
    format_inr(amount).replace("₹ ", "₹")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_indian_words() {
        assert_eq!(rupees_to_words(0.0), "Rupees Zero Only");
        assert_eq!(
            rupees_to_words(125430.50),
            "Rupees One Lakh Twenty-Five Thousand Four Hundred Thirty and Fifty Paise Only"
        );
        assert_eq!(
            rupees_to_words(10000000.0),
            "Rupees One Crore Only"
        );

        let raw_fixtures = include_str!("../../scripts/parity_fixtures.json");
        let parsed: serde_json::Value = serde_json::from_str(raw_fixtures).unwrap();
        for case in parsed["rupees_to_words_cases"].as_array().unwrap() {
            let amount = case["amount"].as_f64().unwrap();
            let expected = case["expected"].as_str().unwrap();
            assert_eq!(rupees_to_words(amount), expected, "amount={}", amount);
        }
    }

    #[test]
    fn test_format_inr() {
        assert_eq!(format_inr(1234567.89), "₹ 12,34,567.89");
        assert_eq!(format_inr(500.0), "₹ 500.00");
        assert_eq!(format_inr(100000.0), "₹ 1,00,000.00");
    }
}
