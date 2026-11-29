//! Parse the Léa "Notes finales / Cote R" page. The page is an HTML frame
//! opened by the mobile app with a one-time SID; the browser layer fetches it,
//! and this module turns its table into bounded JSON. Read-only by construction.
use serde_json::{json, Value};

pub(super) fn parse(html: &str) -> Result<Value, String> {
    let text = text_from_html(html);
    let courses = course_rows(html);
    let programs = program_rows(&text);
    let cote = global_cote(&text);
    if cote.is_none() && courses.is_empty() && programs.is_empty() {
        return Err(
            "Omnivox returned the final-grades page, but no Cote R or course results were found."
                .into(),
        );
    }
    Ok(json!({
        "coteRGlobale": cote,
        "rScore": cote,
        "coteRProgramme": programs,
        "courses": courses,
        "asOf": as_of(&text),
        "source": "Omnivox Notes finales / Cote R",
        "note": "Final grades and Cote R from the Léa notes page. This is not an official transcript; the official bulletin remains in Omnivox."
    }))
}

fn text_from_html(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut index = 0;
    while index < html.len() {
        let rest = &html[index..];
        if rest.starts_with('<') {
            if starts(rest, "<br")
                || starts(rest, "</p")
                || starts(rest, "</div")
                || starts(rest, "</tr")
                || starts(rest, "</td")
                || starts(rest, "</li")
            {
                out.push('\n');
            }
            if let Some(end) = rest.find('>') {
                index += end + 1;
                continue;
            }
            break;
        }
        let character = rest.chars().next().unwrap();
        out.push(character);
        index += character.len_utf8();
    }
    decode_entities(&out).replace('\r', "\n")
}

fn starts(value: &str, prefix: &str) -> bool {
    value
        .as_bytes()
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
}

fn decode_entities(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut index = 0;
    while index < value.len() {
        let rest = &value[index..];
        if rest.starts_with('&') {
            if let Some(end) = rest.find(';') {
                let entity = &rest[1..end];
                let decoded = match entity {
                    "nbsp" => Some(' '),
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" | "#39" | "#x27" => Some('\''),
                    "#160" => Some(' '),
                    _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                        u32::from_str_radix(&entity[2..], 16)
                            .ok()
                            .and_then(char::from_u32)
                    }
                    _ if entity.starts_with('#') => {
                        entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                    }
                    _ => None,
                };
                if let Some(character) = decoded {
                    out.push(character);
                    index += end + 1;
                    continue;
                }
            }
        }
        let character = rest.chars().next().unwrap();
        out.push(character);
        index += character.len_utf8();
    }
    out
}

fn spans(html: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut position = 0;
    while let Some(found) = html[position..].find("class=\"fontCourier8\"") {
        let at = position + found;
        let Some(open) = html[..at].rfind("<span") else {
            break;
        };
        let Some(open_end) = html[at..].find('>') else {
            break;
        };
        let content_start = at + open_end + 1;
        let Some(close) = html[content_start..].find("</span>") else {
            break;
        };
        let content_end = content_start + close;
        result.push(html[content_start..content_end].to_string());
        position = content_end + "</span>".len();
        let _ = open;
    }
    result
}

fn lines(html: &str) -> Vec<String> {
    text_from_html(html)
        .split('\n')
        .map(|line| line.trim().trim_matches('\u{a0}').to_string())
        .collect()
}

fn course_code(value: &str) -> bool {
    let value = value.trim();
    value.len() >= 7
        && value.len() <= 20
        && value
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_digit())
        && value.matches('-').count() >= 2
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
}

fn course_rows(html: &str) -> Vec<Value> {
    let cells = spans(html);
    if cells.len() < 9 {
        return Vec::new();
    }
    let columns: Vec<Vec<String>> = cells.iter().take(9).map(|cell| lines(cell)).collect();
    let codes = &columns[0];
    let indices: Vec<usize> = codes
        .iter()
        .enumerate()
        .filter(|(_, line)| course_code(line))
        .map(|(index, _)| index)
        .collect();
    let title_lines = &columns[1];
    let mut rows = Vec::new();
    for (position, index) in indices.iter().enumerate() {
        let next = indices
            .get(position + 1)
            .copied()
            .unwrap_or(title_lines.len());
        let title = title_lines
            .get(*index..next.min(title_lines.len()))
            .unwrap_or_default()
            .iter()
            .filter(|line| !line.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(" ");
        let value = |column: usize| {
            columns
                .get(column)
                .and_then(|lines| lines.get(*index))
                .cloned()
                .unwrap_or_default()
        };
        rows.push(json!({
            "code": codes[*index],
            "title": title,
            "grade": value(2),
            "remark": value(3),
            "average": value(4),
            "coteR": value(5),
            "units": value(6),
            "session": value(7),
            "establishment": value(8),
        }));
    }
    rows
}

fn program_code(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 6
        && bytes[3] == b'.'
        && bytes[..3].iter().all(u8::is_ascii_digit)
        && bytes[4..].iter().all(u8::is_ascii_alphanumeric)
}

fn number(value: &str) -> Option<f64> {
    value
        .trim()
        .trim_matches(|character: char| {
            !character.is_ascii_digit() && character != '.' && character != ','
        })
        .replace(',', ".")
        .parse()
        .ok()
}

fn program_rows(text: &str) -> Vec<Value> {
    let Some(start) = text.find("Cote R par programme") else {
        return Vec::new();
    };
    let section = &text[start + "Cote R par programme".len()..];
    let section = section.split("Cote R globale").next().unwrap_or(section);
    let lines: Vec<&str> = section
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let mut rows = Vec::new();
    let mut index = 0;
    while index + 2 < lines.len() {
        if program_code(lines[index]) {
            if let Some(cote) = number(lines[index + 2]) {
                rows.push(json!({
                    "code": lines[index],
                    "title": lines[index + 1],
                    "coteR": cote,
                }));
                index += 3;
                continue;
            }
        }
        index += 1;
    }
    rows
}

fn global_cote(text: &str) -> Option<f64> {
    for marker in ["Cote R globale", "Cote R globale est", "R Score"] {
        if let Some(start) = text.find(marker) {
            let rest = &text[start + marker.len()..];
            if let Some(value) = parse_first_number(rest) {
                return Some(value);
            }
        }
    }
    None
}

fn parse_first_number(value: &str) -> Option<f64> {
    let start = value
        .char_indices()
        .find(|(_, character)| character.is_ascii_digit())
        .map(|(index, _)| index)?;
    let rest = &value[start..];
    let end = rest
        .find(|character: char| !character.is_ascii_digit() && character != '.' && character != ',')
        .unwrap_or(rest.len());
    rest[..end].replace(',', ".").parse().ok()
}

fn as_of(text: &str) -> Option<String> {
    let start = text.find("en date du")?;
    let rest = text[start + "en date du".len()..].trim_start();
    let end = rest.find('\n').unwrap_or(rest.len());
    let value = rest[..end].trim();
    (!value.is_empty()).then(|| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> String {
        let cells = [
            "&nbsp;<br>109-201-MA<br>201-SH2-RE<br>",
            "&nbsp;<br>Autodéfense<br>Calcul différentiel pour les<br>sciences humaines<br>",
            "&nbsp;<br>91<br>63<br>",
            "&nbsp;<br>&nbsp;<br>&nbsp;<br>",
            "&nbsp;<br>91<br>65<br>",
            "&nbsp;<br>31.419<br>25.306<br>",
            "&nbsp;<br>1,00<br>2,66<br>",
            "&nbsp;<br>A-2025<br>A-2025<br>",
            "&nbsp;<br>915001<br><br>",
        ];
        let mut html = String::from("<html><body><table class=\"tb-notes\"><tr>");
        for cell in cells {
            html.push_str("<td><span class=\"fontCourier8\">");
            html.push_str(cell);
            html.push_str("</span></td>");
        }
        html.push_str("</tr></table><p>Cote R par programme</p>");
        html.push_str("<p>300.A1</p><p>Sciences humaines</p><p>29.314</p>");
        html.push_str(
            "<p>Cote R globale</p><p>Votre Cote R globale est actuellement de 29.314</p>",
        );
        html.push_str("</html>");
        html
    }

    #[test]
    fn parses_cote_r_and_wrapped_course_titles() {
        let data = parse(&fixture()).unwrap();
        assert_eq!(data["coteRGlobale"], 29.314);
        assert_eq!(data["rScore"], 29.314);
        assert_eq!(data["coteRProgramme"][0]["code"], "300.A1");
        assert_eq!(data["coteRProgramme"][0]["coteR"], 29.314);
        assert_eq!(data["courses"].as_array().unwrap().len(), 2);
        assert_eq!(data["courses"][0]["code"], "109-201-MA");
        assert_eq!(data["courses"][0]["title"], "Autodéfense");
        assert_eq!(
            data["courses"][1]["title"],
            "Calcul différentiel pour les sciences humaines"
        );
        assert_eq!(data["courses"][1]["grade"], "63");
        assert_eq!(data["courses"][1]["coteR"], "25.306");
    }

    #[test]
    fn tag_prefix_check_does_not_split_utf8() {
        assert!(starts("<br>é", "<br"));
        assert!(!starts("<p>é", "</div"));
    }

    #[test]
    fn rejects_a_page_without_results() {
        assert!(parse("<html><body>Chargement</body></html>").is_err());
    }
}
