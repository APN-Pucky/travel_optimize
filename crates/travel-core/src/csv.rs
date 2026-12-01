//! CSV import/export of itinerary data (section 8: data portability).
//!
//! The CSV schema is one row per segment, with the owning journey and itinerary identified
//! by name on every row. This keeps the format flat and easy to edit in a spreadsheet, at the
//! cost of not round-tripping itinerary-level additional costs, connection risks, or IDs:
//! importing a CSV always creates brand-new journeys/itineraries/segments (via the supplied
//! [`crate::model::IdGenerator`]). For a lossless round trip, use JSON export/import instead
//! (see [`crate::TravelCollection`]'s `serde` impl).

use crate::model::{
    Id, IdGenerator, Itinerary, ItineraryId, Journey, JourneyId, Segment, SegmentId, TransportMode,
};

pub const CSV_HEADER: [&str; 15] = [
    "journey",
    "origin",
    "destination",
    "date",
    "itinerary",
    "segment",
    "mode",
    "segment_origin",
    "segment_destination",
    "duration_hours",
    "cost_eur",
    "departure",
    "arrival",
    "overnight",
    "notes",
];

fn csv_escape(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

fn write_row(fields: &[String]) -> String {
    fields
        .iter()
        .map(|f| csv_escape(f))
        .collect::<Vec<_>>()
        .join(",")
}

/// Parses raw CSV text into rows of fields, honoring RFC 4180-style quoting (quoted fields
/// may contain commas and embedded newlines; `""` is an escaped quote).
pub fn parse_csv(input: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' => in_quotes = true,
                ',' => row.push(std::mem::take(&mut field)),
                '\r' => {}
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                }
                _ => field.push(c),
            }
        }
    }
    if !row.is_empty() || !field.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// Serializes a set of journeys to CSV, one row per segment.
pub fn journeys_to_csv(journeys: &[&Journey]) -> String {
    let mut out = String::new();
    out.push_str(&write_row(
        &CSV_HEADER.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
    ));
    out.push('\n');

    for journey in journeys {
        for itinerary in &journey.itineraries {
            for segment in &itinerary.segments {
                let fields = vec![
                    journey.name.clone(),
                    journey.origin.clone(),
                    journey.destination.clone(),
                    journey.date.clone().unwrap_or_default(),
                    itinerary.name.clone(),
                    segment.name.clone(),
                    segment.mode.label().to_string(),
                    segment.origin.clone().unwrap_or_default(),
                    segment.destination.clone().unwrap_or_default(),
                    segment.duration_hours.to_string(),
                    segment.cost_eur.to_string(),
                    segment.departure.clone().unwrap_or_default(),
                    segment.arrival.clone().unwrap_or_default(),
                    segment.overnight.to_string(),
                    segment.notes.clone(),
                ];
                out.push_str(&write_row(&fields));
                out.push('\n');
            }
        }
    }

    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct CsvImportError {
    pub row: usize,
    pub message: String,
}

impl std::fmt::Display for CsvImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "row {}: {}", self.row, self.message)
    }
}

impl std::error::Error for CsvImportError {}

fn non_empty(s: &str) -> Option<String> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Parses CSV text (as produced by [`journeys_to_csv`], or compatibly hand-edited) into a
/// list of fresh [`Journey`] values, allocating new IDs from `id_generator`.
///
/// Rows are grouped into journeys and itineraries by name, preserving first-seen order.
/// Returns every validation problem found rather than stopping at the first.
pub fn csv_to_journeys(
    input: &str,
    id_generator: &mut IdGenerator,
) -> Result<Vec<Journey>, Vec<CsvImportError>> {
    let rows = parse_csv(input);
    let mut errors = Vec::new();
    let mut journeys: Vec<Journey> = Vec::new();

    let data_rows = rows.iter().enumerate().skip(1); // skip header

    for (row_idx, row) in data_rows {
        if row.iter().all(|f| f.trim().is_empty()) {
            continue; // blank line
        }
        if row.len() < CSV_HEADER.len() {
            errors.push(CsvImportError {
                row: row_idx + 1,
                message: format!("expected {} columns, found {}", CSV_HEADER.len(), row.len()),
            });
            continue;
        }

        let journey_name = row[0].trim();
        let itinerary_name = row[4].trim();
        let segment_name = row[5].trim();

        if journey_name.is_empty() || itinerary_name.is_empty() {
            errors.push(CsvImportError {
                row: row_idx + 1,
                message: "journey and itinerary names must not be empty".into(),
            });
            continue;
        }

        let Some(mode) = TransportMode::parse_label(&row[6]) else {
            errors.push(CsvImportError {
                row: row_idx + 1,
                message: format!("unrecognized transport mode '{}'", row[6]),
            });
            continue;
        };

        let duration_hours: f64 = match row[9].trim().parse() {
            Ok(v) => v,
            Err(_) => {
                errors.push(CsvImportError {
                    row: row_idx + 1,
                    message: format!("invalid duration_hours '{}'", row[9]),
                });
                continue;
            }
        };
        let cost_eur: f64 = match row[10].trim().parse() {
            Ok(v) => v,
            Err(_) => {
                errors.push(CsvImportError {
                    row: row_idx + 1,
                    message: format!("invalid cost_eur '{}'", row[10]),
                });
                continue;
            }
        };
        let overnight = matches!(row[13].trim().to_lowercase().as_str(), "true" | "1" | "yes");

        let journey = match journeys.iter_mut().find(|j| j.name == journey_name) {
            Some(j) => j,
            None => {
                let id: Id = id_generator.next_id();
                let mut j = Journey::new(JourneyId(id), journey_name);
                j.origin = row[1].trim().to_string();
                j.destination = row[2].trim().to_string();
                j.date = non_empty(&row[3]);
                journeys.push(j);
                journeys.last_mut().unwrap()
            }
        };

        let itinerary = match journey
            .itineraries
            .iter_mut()
            .find(|it| it.name == itinerary_name)
        {
            Some(it) => it,
            None => {
                let id = id_generator.next_id();
                journey
                    .itineraries
                    .push(Itinerary::new(ItineraryId(id), itinerary_name));
                journey.itineraries.last_mut().unwrap()
            }
        };

        let mut segment = Segment::new(
            SegmentId(id_generator.next_id()),
            if segment_name.is_empty() {
                mode.label().to_string()
            } else {
                segment_name.to_string()
            },
            mode,
        );
        segment.origin = non_empty(&row[7]);
        segment.destination = non_empty(&row[8]);
        segment.duration_hours = duration_hours;
        segment.cost_eur = cost_eur;
        segment.departure = non_empty(&row[11]);
        segment.arrival = non_empty(&row[12]);
        segment.overnight = overnight;
        segment.notes = row[14].clone();

        itinerary.segments.push(segment);
    }

    if errors.is_empty() {
        Ok(journeys)
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TravelCollection;

    fn sample_journey(collection: &mut TravelCollection) -> Journey {
        let mut journey = Journey::new(
            JourneyId(collection.id_generator.next_id()),
            "Rome -> Florence",
        );
        journey.origin = "Rome".into();
        journey.destination = "Florence".into();
        let mut itinerary = Itinerary::new(ItineraryId(collection.id_generator.next_id()), "Train");
        let mut seg = Segment::new(
            SegmentId(collection.id_generator.next_id()),
            "Frecciarossa, with a \"quick\" stop",
            TransportMode::Train,
        );
        seg.duration_hours = 1.5;
        seg.cost_eur = 45.0;
        seg.notes = "Has wifi,\nbook early".into();
        itinerary.segments.push(seg);
        journey.itineraries.push(itinerary);
        journey
    }

    #[test]
    fn parse_csv_handles_quotes_commas_and_embedded_newlines() {
        let input = "a,\"b,c\",\"d\"\"e\"\n\"multi\nline\",f,g\n";
        let rows = parse_csv(input);
        assert_eq!(
            rows,
            vec![
                vec!["a".to_string(), "b,c".to_string(), "d\"e".to_string()],
                vec!["multi\nline".to_string(), "f".to_string(), "g".to_string()],
            ]
        );
    }

    #[test]
    fn export_import_round_trips_core_fields() {
        let mut collection = TravelCollection::default();
        let journey = sample_journey(&mut collection);
        let csv = journeys_to_csv(&[&journey]);

        let mut id_gen = IdGenerator::default();
        let imported = csv_to_journeys(&csv, &mut id_gen).expect("valid csv");
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].name, journey.name);
        assert_eq!(imported[0].itineraries.len(), 1);
        assert_eq!(imported[0].itineraries[0].segments.len(), 1);
        let seg = &imported[0].itineraries[0].segments[0];
        assert_eq!(seg.mode, TransportMode::Train);
        assert_eq!(seg.cost_eur, 45.0);
        assert_eq!(seg.notes, "Has wifi,\nbook early");
    }

    #[test]
    fn import_rejects_unknown_mode_but_reports_all_errors() {
        let csv = "journey,origin,destination,date,itinerary,segment,mode,segment_origin,segment_destination,duration_hours,cost_eur,departure,arrival,overnight,notes\n\
                   A,,,,I,S,Spaceship,,,1,1,,,false,\n\
                   B,,,,I,S,Train,,,notanumber,1,,,false,\n";
        let mut id_gen = IdGenerator::default();
        let result = csv_to_journeys(csv, &mut id_gen);
        let errors = result.unwrap_err();
        assert_eq!(errors.len(), 2);
    }

    #[test]
    fn import_groups_rows_by_journey_and_itinerary_name() {
        let csv = "journey,origin,destination,date,itinerary,segment,mode,segment_origin,segment_destination,duration_hours,cost_eur,departure,arrival,overnight,notes\n\
                   Trip,,,,Plan A,Leg 1,Train,,,1,10,,,false,\n\
                   Trip,,,,Plan A,Leg 2,Walking,,,0.2,0,,,false,\n\
                   Trip,,,,Plan B,Leg 1,Bus,,,2,20,,,false,\n";
        let mut id_gen = IdGenerator::default();
        let journeys = csv_to_journeys(csv, &mut id_gen).unwrap();
        assert_eq!(journeys.len(), 1);
        assert_eq!(journeys[0].itineraries.len(), 2);
        assert_eq!(journeys[0].itineraries[0].segments.len(), 2);
        assert_eq!(journeys[0].itineraries[1].segments.len(), 1);
    }

    #[test]
    fn import_empty_csv_yields_no_journeys() {
        let mut id_gen = IdGenerator::default();
        let journeys = csv_to_journeys("", &mut id_gen).unwrap();
        assert!(journeys.is_empty());
        let header_only = "journey,origin,destination,date,itinerary,segment,mode,segment_origin,segment_destination,duration_hours,cost_eur,departure,arrival,overnight,notes\n";
        let journeys = csv_to_journeys(header_only, &mut id_gen).unwrap();
        assert!(journeys.is_empty());
    }
}
