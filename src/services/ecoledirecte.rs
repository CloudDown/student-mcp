//! EcoleDirecte read-only student tools using the signed-in browser profile.
use super::date::{self, Date};
use super::Service;
use crate::config::EcoleDirecteConfig;
use serde_json::{json, Value};

pub struct EcoleDirecteClient {
    browser: crate::browser::Connection,
}

impl EcoleDirecteClient {
    pub fn new(config: EcoleDirecteConfig) -> Self {
        Self {
            browser: crate::browser::Connection::new(
                Service::EcoleDirecte,
                &config.base_url,
                &config.token,
            ),
        }
    }

    fn identity(&self) -> Result<Value, String> {
        self.browser.ecoledirecte_identity()
    }

    fn request(&self, path: &str, body: Value) -> Result<Value, String> {
        self.browser.ecoledirecte_request(path, &body)
    }

    pub fn whoami(&self) -> Result<Value, String> {
        let identity = self.identity()?;
        Ok(json!({
            "id": identity.get("id"),
            "name": identity.get("name"),
            "login": identity.get("login"),
            "school": identity.get("school"),
            "type": identity.get("type"),
            "service": "ecoledirecte"
        }))
    }

    fn student_id(&self) -> Result<i64, String> {
        self.identity()?
            .get("id")
            .and_then(Value::as_i64)
            .filter(|id| *id > 0)
            .ok_or_else(|| "EcoleDirecte did not identify the connected student.".into())
    }

    pub fn homework(&self, date: Option<&str>) -> Result<Value, String> {
        let id = self.student_id()?;
        if let Some(date) = date {
            let date = Date::parse_iso(date)?;
            let response = self.request(
                &format!("eleves/{id}/cahierdetexte/{}.awp", date.format_iso()),
                json!({}),
            )?;
            let data = response.get("data").cloned().unwrap_or_else(|| json!({}));
            let subjects = data
                .get("matieres")
                .and_then(Value::as_array)
                .map(|items| items.iter().map(summarize_homework_day).collect::<Vec<_>>())
                .unwrap_or_default();
            return Ok(json!({
                "date": date.format_iso(),
                "subjects": subjects,
                "coverage": "EcoleDirecte cahier de texte for this date. Content marked as HTML from the school."
            }));
        }
        let response = self.request(&format!("eleves/{id}/cahierdetexte.awp"), json!({}))?;
        let data = response.get("data").cloned().unwrap_or_else(|| json!({}));
        let mut days = Vec::new();
        if let Some(map) = data.as_object() {
            for (day, items) in map {
                let entries = items
                    .as_array()
                    .map(|items| {
                        items
                            .iter()
                            .map(|item| {
                                json!({
                                    "id": item.get("idDevoir"),
                                    "subject": item.get("matiere"),
                                    "code": item.get("codeMatiere"),
                                    "given": item.get("donneLe"),
                                    "done": item.get("effectue"),
                                    "online_submission": item.get("rendreEnLigne"),
                                    "quiz": item.get("interrogation"),
                                    "attachments": item.get("documentsAFaire"),
                                })
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                days.push(json!({"date": day, "homework": entries}));
            }
        }
        days.sort_by(|a, b| a["date"].as_str().cmp(&b["date"].as_str()));
        Ok(json!({
            "days": days,
            "coverage": "EcoleDirecte work-to-do list from today onward; pass date for the full content of one day. Content marked as HTML from the school."
        }))
    }

    pub fn timetable(&self, from: Option<&str>, to: Option<&str>) -> Result<Value, String> {
        let (from, to) = date::range(&json!({"from": from, "to": to}), 7, 31)?;
        let id = self.student_id()?;
        let response = self.request(
            &format!("E/{id}/emploidutemps.awp"),
            json!({
                "dateDebut": from.format_iso(),
                "dateFin": to.format_iso(),
                "avecTrous": false
            }),
        )?;
        let courses = response
            .get("data")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|item| {
                        json!({
                            "id": item.get("id"),
                            "subject": item.get("matiere").or_else(|| item.get("text")),
                            "title": item.get("text"),
                            "type": item.get("typeCours"),
                            "start": item.get("start_date"),
                            "end": item.get("end_date"),
                            "room": item.get("salle"),
                            "teacher": item.get("prof"),
                            "group": item.get("groupe"),
                            "class": item.get("classe"),
                            "cancelled": item.get("isAnnule"),
                            "modified": item.get("isModifie"),
                            "exempt": item.get("dispense"),
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Ok(json!({
            "from": from.format_iso(),
            "to": to.format_iso(),
            "courses": courses
        }))
    }

    pub fn grades(&self) -> Result<Value, String> {
        let id = self.student_id()?;
        let response = self.request(
            &format!("eleves/{id}/notes.awp"),
            json!({"anneeScolaire": ""}),
        )?;
        let data = response.get("data").cloned().unwrap_or_else(|| json!({}));
        let periods = data
            .get("periodes")
            .and_then(Value::as_array)
            .map(|periods| {
                periods
                    .iter()
                    .map(|period| {
                        let ensemble = period.get("ensembleMatieres");
                        let subjects = ensemble
                            .and_then(|value| value.get("disciplines"))
                            .and_then(Value::as_array)
                            .map(|subjects| {
                                subjects
                                    .iter()
                                    .map(|subject| {
                                        json!({
                                            "name": subject.get("discipline"),
                                            "code": subject.get("codeMatiere"),
                                            "average": subject.get("moyenne"),
                                            "class_average": subject.get("moyenneClasse"),
                                            "min": subject.get("moyenneMin"),
                                            "max": subject.get("moyenneMax"),
                                            "coefficient": subject.get("coef"),
                                        })
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default();
                        json!({
                            "name": period.get("periode"),
                            "code": period.get("codePeriode"),
                            "start": period.get("dateDebut"),
                            "end": period.get("dateFin"),
                            "closed": period.get("cloture"),
                            "year": period.get("annuel"),
                            "average": ensemble.and_then(|value| value.get("moyenneGenerale")),
                            "class_average": ensemble.and_then(|value| value.get("moyenneClasse")),
                            "subjects": subjects,
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let notes = data
            .get("notes")
            .and_then(Value::as_array)
            .map(|notes| {
                notes
                    .iter()
                    .map(|note| {
                        json!({
                            "subject": note.get("libelleMatiere"),
                            "code": note.get("codeMatiere"),
                            "title": note.get("devoir"),
                            "kind": note.get("typeDevoir"),
                            "mark": note.get("valeur"),
                            "out_of": note.get("noteSur"),
                            "coefficient": note.get("coef"),
                            "date": note.get("date"),
                            "period": note.get("codePeriode"),
                            "comment": note.get("commentaire"),
                            "not_significant": note.get("nonSignificatif"),
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Ok(json!({
            "periods": periods,
            "grades": notes,
            "coverage": "EcoleDirecte notes as returned for the connected student; check whether an evaluation is marked non-significant."
        }))
    }
}

fn decode_html(value: Option<&Value>) -> Option<String> {
    let raw = value?.as_str()?;
    if raw.is_empty() {
        return Some(String::new());
    }
    use base64::Engine;
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(raw)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok());
    Some(decoded.unwrap_or_else(|| raw.to_string()))
}

fn summarize_homework_day(item: &Value) -> Value {
    let assignment = item.get("aFaire");
    let content = assignment
        .and_then(|value| value.get("contenu"))
        .or_else(|| item.get("contenu"))
        .and_then(|value| {
            if let Some(text) = value.as_str() {
                decode_html(Some(&Value::String(text.to_string())))
            } else {
                None
            }
        });
    json!({
        "subject": item.get("matiere"),
        "code": item.get("codeMatiere"),
        "title": item.get("libelleMatiere"),
        "class": item.get("entityLibelle"),
        "group": item.get("entityCode"),
        "content": content,
        "assignment": assignment.map(|value| json!({
            "id": value.get("idDevoir"),
            "done": value.get("effectue"),
            "online_submission": value.get("rendreEnLigne"),
            "attachments": value.get("documentsAFaire"),
            "content": value.get("contenu").and_then(|_| decode_html(value.get("contenu"))),
        })),
    })
}

pub fn tools() -> Vec<Value> {
    vec![
        json!({"name":"ecoledirecte_status","description":"Check the connected EcoleDirecte account.","inputSchema":{"type":"object","properties":{}},"annotations":{"readOnlyHint":true}}),
        json!({"name":"ecoledirecte_homework","description":"EcoleDirecte cahier de texte. Omit date for the work-to-do list; pass date (YYYY-MM-DD) for the detailed homework of one day.","inputSchema":{"type":"object","properties":{"date":{"type":"string","pattern":"^\\d{4}-\\d{2}-\\d{2}$","description":"Optional day to read in detail."}}},"annotations":{"readOnlyHint":true}}),
        json!({"name":"ecoledirecte_timetable","description":"EcoleDirecte timetable between two dates (YYYY-MM-DD). Defaults to the next 7 days; maximum 31 days.","inputSchema":{"type":"object","properties":{"from":{"type":"string","pattern":"^\\d{4}-\\d{2}-\\d{2}$"},"to":{"type":"string","pattern":"^\\d{4}-\\d{2}-\\d{2}$"}}},"annotations":{"readOnlyHint":true}}),
        json!({"name":"ecoledirecte_grades","description":"EcoleDirecte grades: period averages and subjects, plus individual evaluations.","inputSchema":{"type":"object","properties":{}},"annotations":{"readOnlyHint":true}}),
    ]
}

pub(crate) fn dispatch(
    client: &EcoleDirecteClient,
    name: &str,
    args: &Value,
) -> Result<Value, String> {
    match name {
        "ecoledirecte_status" => client.whoami(),
        "ecoledirecte_homework" => client.homework(args.get("date").and_then(Value::as_str)),
        "ecoledirecte_timetable" => client.timetable(
            args.get("from").and_then(Value::as_str),
            args.get("to").and_then(Value::as_str),
        ),
        "ecoledirecte_grades" => client.grades(),
        _ => Err(format!("Unknown tool \"{name}\".")),
    }
}
