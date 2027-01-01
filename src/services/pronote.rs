//! Pronote read-only student tools. Interactive browser sign-in captures a
//! live protocol session once; later tool calls reuse it and report when Pronote
//! requires the student to reconnect.
use super::date::{self, Date};
use crate::config::PronoteConfig;
use aes::cipher::{block_padding::Pkcs7, BlockModeEncrypt, KeyIvInit};
use md5::{Digest, Md5};
use serde_json::{json, Value};
use std::time::Duration;

type Aes128CbcEnc = cbc::Encryptor<aes::Aes128>;

pub struct PronoteClient {
    config: PronoteConfig,
    agent: ureq::Agent,
}

impl PronoteClient {
    pub fn new(config: PronoteConfig) -> Self {
        Self {
            agent: ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(30))
                .redirects(0)
                .user_agent(crate::session::BROWSER_UA)
                .build(),
            config,
        }
    }

    fn parse_bytes(value: &Value, length: usize) -> Result<Vec<u8>, String> {
        let bytes = value
            .as_array()
            .ok_or_else(|| "Pronote session is incomplete. Reconnect this account.".to_string())?;
        if bytes.len() != length {
            return Err("Pronote session is incomplete. Reconnect this account.".into());
        }
        bytes
            .iter()
            .map(|value| {
                value
                    .as_u64()
                    .filter(|byte| *byte <= 255)
                    .map(|byte| byte as u8)
                    .ok_or_else(|| {
                        "Pronote session is invalid. Reconnect this account.".to_string()
                    })
            })
            .collect()
    }

    fn md5(bytes: &[u8]) -> [u8; 16] {
        let mut hasher = Md5::new();
        hasher.update(bytes);
        hasher.finalize().into()
    }

    fn encrypted_order(key: &[u8], iv: &[u8], order: i64) -> Result<String, String> {
        let key = Self::md5(key);
        let iv = Self::md5(iv);
        let plain = order.to_string();
        let mut buffer = vec![0u8; plain.len() + 16];
        buffer[..plain.len()].copy_from_slice(plain.as_bytes());
        let encrypted = Aes128CbcEnc::new(&key.into(), &iv.into())
            .encrypt_padded::<Pkcs7>(&mut buffer, plain.len())
            .map_err(|_| "Cannot encode Pronote request.".to_string())?;
        Ok(encrypted.iter().map(|byte| format!("{byte:02x}")).collect())
    }

    fn request(&self, name: &str, data: Value, onglet: Option<u32>) -> Result<Value, String> {
        crate::browser::with_pronote_session(&self.config.token, |session| {
            let endpoint = session["endpoint"]
                .as_str()
                .ok_or("Pronote session is incomplete. Reconnect this account.")?
                .trim_end_matches('/')
                .to_string();
            let session_id = session["session"]
                .as_i64()
                .filter(|id| *id > 0)
                .ok_or("Pronote session is incomplete. Reconnect this account.")?;
            let genre = session["genre"]
                .as_i64()
                .filter(|genre| *genre > 0)
                .ok_or("Pronote session is incomplete. Reconnect this account.")?;
            let order = session["order"]
                .as_i64()
                .filter(|order| *order > 0)
                .ok_or("Pronote session is incomplete. Reconnect this account.")?;
            let key = Self::parse_bytes(&session["key"], 32)?;
            let iv = Self::parse_bytes(&session["iv"], 16)?;
            let number = Self::encrypted_order(&key, &iv, order)?;
            let mut data_sec = serde_json::Map::new();
            if let Some(onglet) = onglet {
                data_sec.insert("Signature".into(), json!({"onglet": onglet}));
            }
            data_sec.insert("data".into(), data);
            let body = json!({
                "session": session_id,
                "no": number,
                "id": name,
                "dataSec": Value::Object(data_sec)
            });
            let url = format!("{endpoint}/appelfonction/{genre}/{session_id}/{number}");
            let response = self
                .agent
                .post(&url)
                .set("Content-Type", "application/json")
                .send_json(body);
            let value = match response {
                Ok(response) if response.status() == 200 => {
                    response.into_json::<Value>().map_err(|_| {
                        "Pronote did not return JSON. Reconnect if the session expired.".to_string()
                    })?
                }
                Ok(response) => {
                    return Ok(Err(format!(
                        "Pronote returned HTTP error {}.",
                        response.status()
                    )))
                }
                Err(ureq::Error::Status(code, _)) => {
                    return Ok(Err(match code {
                        401 | 403 => {
                            "Pronote refused the session. Reconnect this account in student-mcp."
                                .into()
                        }
                        _ => format!("Pronote returned HTTP error {code}."),
                    }))
                }
                Err(_) => return Ok(Err(
                    "Cannot reach Pronote. Check the school address and your Internet connection."
                        .into(),
                )),
            };
            // A request was sent: never replay the same order number.
            session["order"] = json!(order + 2);
            if let Some(error) = value.get("Erreur") {
                let code = error.get("G").and_then(Value::as_i64);
                let title = error
                    .get("Titre")
                    .and_then(Value::as_str)
                    .unwrap_or("Pronote refused the request.");
                return Ok(Err(
                    if matches!(code, Some(10 | 22 | 13)) || title.to_lowercase().contains("expir")
                    {
                        "Pronote session expired. Reconnect this account in student-mcp.".into()
                    } else {
                        format!("Pronote error: {title}")
                    },
                ));
            }
            let data = value
                .get("dataSec")
                .and_then(|sec| sec.get("data"))
                .cloned()
                .unwrap_or(Value::Null);
            if data
                .get("Signature")
                .and_then(|signature| signature.get("Erreur"))
                .and_then(Value::as_bool)
                == Some(true)
            {
                let message = data["Signature"]["MessageErreur"]
                    .as_str()
                    .unwrap_or("Pronote refused the request.");
                return Ok(Err(format!("Pronote error: {message}")));
            }
            Ok(Ok(data))
        })?
    }

    fn snapshot_info(&self) -> Result<(String, Vec<Value>, Date), String> {
        crate::browser::with_pronote_session(&self.config.token, |session| {
            let user = session["user"].as_str().unwrap_or("").to_string();
            let periods = session["general"]["ListePeriodes"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let start = session["general"]["PremierLundi"]["V"]
                .as_str()
                .and_then(Date::parse_fr)
                .ok_or("Pronote session has no school-year start date. Reconnect this account.")?;
            Ok((user, periods, start))
        })
    }

    fn resource(&self) -> Result<Value, String> {
        crate::browser::with_pronote_session(&self.config.token, |session| {
            session
                .get("ressource")
                .cloned()
                .filter(Value::is_object)
                .ok_or_else(|| {
                    "Pronote session has no student resource. Reconnect this account.".to_string()
                })
        })
    }

    fn week(&self, date: Date, start: Date) -> i64 {
        1 + date.diff_days(start).div_euclid(7)
    }

    pub fn whoami(&self) -> Result<Value, String> {
        self.request("Navigation", json!({"onglet": 7, "ongletPrec": 7}), Some(7))?;
        let (user, _, _) = self.snapshot_info()?;
        Ok(json!({"name": user, "service": "pronote"}))
    }

    pub fn homework(&self, from: Option<&str>, to: Option<&str>) -> Result<Value, String> {
        let (from, to) = date::range(&json!({"from": from, "to": to}), 14, 60)?;
        let (_, _, start) = self.snapshot_info()?;
        let first = self.week(from, start);
        let last = self.week(to, start);
        let data = self.request(
            "PageCahierDeTexte",
            json!({"domaine": {"_T": 8, "V": format!("[{first}..{last}]")}}),
            Some(88),
        )?;
        let items = data
            .get("ListeTravauxAFaire")
            .and_then(|value| value.get("V"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut homework = Vec::new();
        for item in &items {
            let due = item
                .get("PourLe")
                .and_then(|value| value.get("V"))
                .and_then(Value::as_str);
            let due_date = due.and_then(Date::parse_fr);
            if due_date.is_some_and(|date| date < from || date > to) {
                continue;
            }
            let subject = item
                .get("Matiere")
                .and_then(|value| value.get("V"))
                .and_then(|value| value.get("L"))
                .cloned()
                .unwrap_or(Value::Null);
            let teachers = item
                .get("listeProfesseurs")
                .and_then(|value| value.get("V"))
                .and_then(Value::as_array)
                .map(|list| {
                    list.iter()
                        .filter_map(|t| t.get("L").cloned())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            homework.push(json!({
                "id": item.get("N"),
                "subject": subject,
                "due": due,
                "given": item.get("DonneLe").and_then(|value| value.get("V")),
                "done": item.get("TAFFait"),
                "description": item.get("descriptif").and_then(|value| value.get("V")),
                "online_submission": item.get("avecRendu"),
                "teachers": teachers,
            }));
        }
        Ok(json!({
            "from": from.format_iso(),
            "to": to.format_iso(),
            "homework": homework,
            "coverage": "Pronote cahier de textes for the selected weeks, filtered to due dates in the requested range. Descriptions are HTML from the school."
        }))
    }

    pub fn timetable(&self, from: Option<&str>, to: Option<&str>) -> Result<Value, String> {
        let (from, to) = date::range(&json!({"from": from, "to": to}), 7, 31)?;
        let (_, _, start) = self.snapshot_info()?;
        let resource = self.resource()?;
        let first = self.week(from, start);
        let last = self.week(to, start);
        let mut courses = Vec::new();
        for week in first..=last {
            let data = self.request(
                "PageEmploiDuTemps",
                json!({
                    "ressource": resource,
                    "Ressource": resource,
                    "numeroSemaine": week,
                    "NumeroSemaine": week,
                    "avecAbsencesEleve": false,
                    "avecConseilDeClasse": true,
                    "estEDTPermanence": false,
                    "avecAbsencesRessource": true,
                    "avecDisponibilites": true,
                    "avecInfosPrefsGrille": true
                }),
                Some(16),
            )?;
            let list = data
                .get("ListeCours")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for lesson in &list {
                let start_text = lesson
                    .get("DateDuCours")
                    .and_then(|value| value.get("V"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let date = Date::parse_fr(start_text);
                if date.is_some_and(|date| date < from || date > to) {
                    continue;
                }
                let mut subject = Value::Null;
                let mut teachers = Vec::new();
                let mut rooms = Vec::new();
                let mut groups = Vec::new();
                if let Some(contents) = lesson
                    .get("ListeContenus")
                    .and_then(|value| value.get("V"))
                    .and_then(Value::as_array)
                {
                    for content in contents {
                        match content.get("G").and_then(Value::as_u64) {
                            Some(16) => subject = content.get("L").cloned().unwrap_or(Value::Null),
                            Some(3) => {
                                if let Some(name) = content.get("L").cloned() {
                                    teachers.push(name);
                                }
                            }
                            Some(17) => {
                                if let Some(name) = content.get("L").cloned() {
                                    rooms.push(name);
                                }
                            }
                            Some(2) => {
                                if let Some(name) = content.get("L").cloned() {
                                    groups.push(name);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                courses.push(json!({
                    "start": start_text,
                    "end": lesson.get("DateDuCoursFin").and_then(|value| value.get("V")),
                    "slot": lesson.get("place"),
                    "duration": lesson.get("duree"),
                    "subject": subject,
                    "teachers": teachers,
                    "rooms": rooms,
                    "groups": groups,
                    "cancelled": lesson.get("estAnnule").and_then(Value::as_bool).unwrap_or(false),
                    "exempt": lesson.get("dispenseEleve").and_then(Value::as_bool).unwrap_or(false),
                    "modified": lesson.get("estModifie").and_then(Value::as_bool).unwrap_or(false),
                }));
            }
        }
        courses.sort_by(|a, b| a["start"].as_str().cmp(&b["start"].as_str()));
        Ok(json!({
            "from": from.format_iso(),
            "to": to.format_iso(),
            "courses": courses
        }))
    }

    pub fn grades(&self, period_name: Option<&str>) -> Result<Value, String> {
        let (_, periods, _) = self.snapshot_info()?;
        if periods.is_empty() {
            return Err("Pronote did not return any school periods for this account.".into());
        }
        let today = Date::today();
        let chosen = if let Some(name) = period_name.map(str::trim).filter(|name| !name.is_empty())
        {
            periods
                .iter()
                .find(|period| {
                    period
                        .get("L")
                        .and_then(Value::as_str)
                        .is_some_and(|label| label.eq_ignore_ascii_case(name))
                        || period.get("N").and_then(Value::as_str) == Some(name)
                })
                .cloned()
                .ok_or_else(|| {
                    let names = periods
                        .iter()
                        .filter_map(|period| period.get("L").and_then(Value::as_str))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("Unknown Pronote period. Available periods: {names}.")
                })?
        } else {
            periods
                .iter()
                .find(|period| {
                    let start = period
                        .get("dateDebut")
                        .and_then(|value| value.get("V"))
                        .and_then(Value::as_str)
                        .and_then(Date::parse_fr);
                    let end = period
                        .get("dateFin")
                        .and_then(|value| value.get("V"))
                        .and_then(Value::as_str)
                        .and_then(Date::parse_fr);
                    start.is_some_and(|start| start <= today) && end.is_some_and(|end| today <= end)
                })
                .or_else(|| {
                    periods.iter().rev().find(|period| {
                        period
                            .get("dateDebut")
                            .and_then(|value| value.get("V"))
                            .and_then(Value::as_str)
                            .and_then(Date::parse_fr)
                            .is_some_and(|start| start <= today)
                    })
                })
                .unwrap_or(&periods[0])
                .clone()
        };
        let data = self.request(
            "DernieresNotes",
            json!({"periode": {
                "N": chosen.get("N"),
                "L": chosen.get("L"),
                "G": chosen.get("G")
            }}),
            Some(198),
        )?;
        let subjects = data
            .get("listeServices")
            .and_then(|value| value.get("V"))
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .map(|subject| {
                        json!({
                            "name": subject.get("L"),
                            "average": subject.get("moyEleve").and_then(|v| v.get("V")),
                            "scale": subject.get("baremeMoyEleve").and_then(|v| v.get("V")),
                            "class_average": subject.get("moyClasse").and_then(|v| v.get("V")),
                            "min": subject.get("moyMin").and_then(|v| v.get("V")),
                            "max": subject.get("moyMax").and_then(|v| v.get("V")),
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let grades = data
            .get("listeDevoirs")
            .and_then(|value| value.get("V"))
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .map(|grade| {
                        json!({
                            "id": grade.get("N"),
                            "subject": grade.get("service").and_then(|v| v.get("V")).and_then(|v| v.get("L")),
                            "mark": grade.get("note").and_then(|v| v.get("V")),
                            "out_of": grade.get("bareme").and_then(|v| v.get("V")),
                            "date": grade.get("date").and_then(|v| v.get("V")),
                            "coefficient": grade.get("coefficient"),
                            "average": grade.get("moyenne").and_then(|v| v.get("V")),
                            "min": grade.get("noteMin").and_then(|v| v.get("V")),
                            "max": grade.get("noteMax").and_then(|v| v.get("V")),
                            "comment": grade.get("commentaire"),
                            "bonus": grade.get("estBonus"),
                            "optional": grade.get("estFacultatif"),
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Ok(json!({
            "period": {
                "name": chosen.get("L"),
                "id": chosen.get("N"),
                "start": chosen.get("dateDebut").and_then(|v| v.get("V")),
                "end": chosen.get("dateFin").and_then(|v| v.get("V")),
            },
            "average": data.get("moyGenerale").and_then(|v| v.get("V")),
            "class_average": data.get("moyGeneraleClasse").and_then(|v| v.get("V")),
            "scale": data.get("baremeMoyGenerale").and_then(|v| v.get("V")),
            "subjects": subjects,
            "grades": grades,
            "coverage": "Pronote DernieresNotes for the selected period. Check each subject average and grade scale; values are school-reported, not a computed overall average."
        }))
    }
}

pub fn tools() -> Vec<Value> {
    vec![
        json!({"name":"pronote_status","description":"Check the connected Pronote account.","inputSchema":{"type":"object","properties":{}},"annotations":{"readOnlyHint":true}}),
        json!({"name":"pronote_homework","description":"Pronote cahier de textes (work to do) between two dates (YYYY-MM-DD). Defaults to the next 14 days; maximum 60 days. Descriptions are HTML from the school.","inputSchema":{"type":"object","properties":{"from":{"type":"string","pattern":"^\\d{4}-\\d{2}-\\d{2}$"},"to":{"type":"string","pattern":"^\\d{4}-\\d{2}-\\d{2}$"}}},"annotations":{"readOnlyHint":true}}),
        json!({"name":"pronote_timetable","description":"Pronote timetable between two dates (YYYY-MM-DD). Defaults to the next 7 days; maximum 31 days.","inputSchema":{"type":"object","properties":{"from":{"type":"string","pattern":"^\\d{4}-\\d{2}-\\d{2}$"},"to":{"type":"string","pattern":"^\\d{4}-\\d{2}-\\d{2}$"}}},"annotations":{"readOnlyHint":true}}),
        json!({"name":"pronote_grades","description":"Pronote grades for one period: overall and subject averages plus the grade list. Omit period for the current term; pass the period name from a previous response to switch.","inputSchema":{"type":"object","properties":{"period":{"type":"string","description":"Period name such as Trimestre 1."}}},"annotations":{"readOnlyHint":true}}),
    ]
}

pub(crate) fn dispatch(client: &PronoteClient, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "pronote_status" => client.whoami(),
        "pronote_homework" => client.homework(
            args.get("from").and_then(Value::as_str),
            args.get("to").and_then(Value::as_str),
        ),
        "pronote_timetable" => client.timetable(
            args.get("from").and_then(Value::as_str),
            args.get("to").and_then(Value::as_str),
        ),
        "pronote_grades" => client.grades(args.get("period").and_then(Value::as_str)),
        _ => Err(format!("Unknown tool \"{name}\".")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_encryption_matches_pronote_javascript() {
        let key = [
            158, 72, 80, 238, 182, 13, 185, 198, 75, 115, 123, 252, 75, 84, 239, 233, 17, 254, 30,
            214, 210, 49, 85, 73, 48, 97, 115, 169, 235, 16, 255, 153,
        ];
        let iv = [
            144, 254, 109, 234, 238, 50, 51, 242, 170, 105, 58, 0, 204, 85, 174, 141,
        ];
        assert_eq!(
            PronoteClient::encrypted_order(&key, &iv, 1).unwrap(),
            "4d24c7bc2149ce1430f625f96ac5a9dd"
        );
    }

    #[test]
    fn date_helpers_parse_and_shift_dates() {
        let start = Date::parse_fr("31/08/2026").unwrap();
        assert_eq!(start.format_iso(), "2026-08-31");
        assert_eq!(start.add_days(7).format_iso(), "2026-09-07");
        assert_eq!(Date::parse_iso("2026-09-07").unwrap(), start.add_days(7));
        assert_eq!(start.diff_days(Date::parse_iso("2026-09-07").unwrap()), -7);
    }
}
