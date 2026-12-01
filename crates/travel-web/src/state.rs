//! Global application state: the travel collection itself, plus UI-only state (selection,
//! active tab, theme, transient notices). Holds the only mutation methods the UI calls into;
//! every method ultimately goes through `travel-core` for any actual domain logic.

use leptos::prelude::*;
use travel_core::*;

use crate::storage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Editor,
    Results,
    Sensitivity,
    Compare,
    Parameters,
    DataManagement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemePref {
    System,
    Light,
    Dark,
}

impl ThemePref {
    pub fn as_attr(&self) -> Option<&'static str> {
        match self {
            ThemePref::System => None,
            ThemePref::Light => Some("light"),
            ThemePref::Dark => Some("dark"),
        }
    }

    pub fn storage_value(&self) -> &'static str {
        match self {
            ThemePref::System => "system",
            ThemePref::Light => "light",
            ThemePref::Dark => "dark",
        }
    }

    pub fn from_storage_value(s: &str) -> ThemePref {
        match s {
            "light" => ThemePref::Light,
            "dark" => ThemePref::Dark,
            _ => ThemePref::System,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Info(String),
    Error(String),
}

#[derive(Clone, Copy)]
pub struct AppState {
    pub collection: RwSignal<TravelCollection>,
    pub selected_journey: RwSignal<Option<JourneyId>>,
    pub compare_set: RwSignal<Vec<JourneyId>>,
    pub active_tab: RwSignal<Tab>,
    pub theme: RwSignal<ThemePref>,
    pub notice: RwSignal<Option<Notice>>,
}

fn load_initial_collection() -> (TravelCollection, Option<Notice>) {
    match storage::load(storage::STATE_KEY) {
        None => (example_collection(), None),
        Some(raw) => match serde_json::from_str::<TravelCollection>(&raw) {
            Ok(collection) if collection.schema_version <= SCHEMA_VERSION => (collection, None),
            Ok(_) => (
                example_collection(),
                Some(Notice::Error(
                    "Saved data uses a newer format than this app supports; loaded example data instead.".into(),
                )),
            ),
            Err(_) => (
                example_collection(),
                Some(Notice::Error(
                    "Saved data was corrupted and could not be loaded; loaded example data instead.".into(),
                )),
            ),
        },
    }
}

impl AppState {
    pub fn new() -> Self {
        let (initial, notice) = load_initial_collection();
        let first_journey = initial.journeys.first().map(|j| j.id);
        let theme = storage::load(storage::THEME_KEY)
            .map(|v| ThemePref::from_storage_value(&v))
            .unwrap_or(ThemePref::System);

        let state = AppState {
            collection: RwSignal::new(initial),
            selected_journey: RwSignal::new(first_journey),
            compare_set: RwSignal::new(Vec::new()),
            active_tab: RwSignal::new(Tab::Editor),
            theme: RwSignal::new(theme),
            notice: RwSignal::new(notice),
        };

        // Persist on every change. Effects run once immediately then on every dependency
        // change, so this also performs the first save for brand-new (example-seeded) state.
        let collection = state.collection;
        Effect::new(move |_| {
            let json = serde_json::to_string(&collection.get()).unwrap_or_default();
            storage::save(storage::STATE_KEY, &json);
        });

        let theme = state.theme;
        Effect::new(move |_| {
            let pref = theme.get();
            storage::save(storage::THEME_KEY, pref.storage_value());
            if let Some(document) = web_sys::window().and_then(|w| w.document()) {
                if let Some(root) = document.document_element() {
                    match pref.as_attr() {
                        Some(value) => {
                            let _ = root.set_attribute("data-theme", value);
                        }
                        None => {
                            let _ = root.remove_attribute("data-theme");
                        }
                    }
                }
            }
        });

        state
    }

    pub fn notify_info(&self, message: impl Into<String>) {
        self.notice.set(Some(Notice::Info(message.into())));
    }

    pub fn notify_error(&self, message: impl Into<String>) {
        self.notice.set(Some(Notice::Error(message.into())));
    }

    pub fn dismiss_notice(&self) {
        self.notice.set(None);
    }

    // ---- Journeys -----------------------------------------------------------------

    pub fn add_journey(&self) {
        self.collection.update(|c| {
            let id = JourneyId(c.id_generator.next_id());
            let mut journey = Journey::new(id, "New journey");
            journey.itineraries.push(Itinerary::new(
                ItineraryId(c.id_generator.next_id()),
                "Option 1",
            ));
            c.journeys.push(journey);
            self.selected_journey.set(Some(id));
        });
    }

    pub fn duplicate_journey(&self, id: JourneyId) {
        self.collection.update(|c| {
            let mut id_gen = c.id_generator.clone();
            if let Some(journey) = c.journey(id) {
                let copy = journey.duplicate(&mut id_gen);
                let new_id = copy.id;
                c.journeys.push(copy);
                c.id_generator = id_gen;
                self.selected_journey.set(Some(new_id));
            }
        });
    }

    pub fn delete_journey(&self, id: JourneyId) {
        self.collection.update(|c| {
            c.journeys.retain(|j| j.id != id);
        });
        if self.selected_journey.get() == Some(id) {
            let next = self.collection.get().journeys.first().map(|j| j.id);
            self.selected_journey.set(next);
        }
        self.compare_set.update(|set| set.retain(|&j| j != id));
    }

    pub fn rename_journey(&self, id: JourneyId, name: String) {
        self.collection.update(|c| {
            if let Some(journey) = c.journey_mut(id) {
                journey.name = name;
            }
        });
    }

    pub fn toggle_compare(&self, id: JourneyId) {
        self.compare_set.update(|set| {
            if let Some(pos) = set.iter().position(|&j| j == id) {
                set.remove(pos);
            } else {
                set.push(id);
            }
        });
    }

    // ---- Itineraries ---------------------------------------------------------------

    pub fn add_itinerary(&self, journey_id: JourneyId) {
        self.collection.update(|c| {
            let id = ItineraryId(c.id_generator.next_id());
            let n = c
                .journey(journey_id)
                .map(|j| j.itineraries.len() + 1)
                .unwrap_or(1);
            if let Some(journey) = c.journey_mut(journey_id) {
                journey
                    .itineraries
                    .push(Itinerary::new(id, format!("Option {n}")));
            }
        });
    }

    pub fn duplicate_itinerary(&self, journey_id: JourneyId, itinerary_id: ItineraryId) {
        self.collection.update(|c| {
            let mut id_gen = c.id_generator.clone();
            let duplicate = c
                .journey(journey_id)
                .and_then(|j| j.itinerary(itinerary_id))
                .map(|it| it.duplicate(&mut id_gen));
            if let Some(duplicate) = duplicate {
                if let Some(journey) = c.journey_mut(journey_id) {
                    journey.itineraries.push(duplicate);
                }
                c.id_generator = id_gen;
            }
        });
    }

    pub fn delete_itinerary(&self, journey_id: JourneyId, itinerary_id: ItineraryId) {
        self.collection.update(|c| {
            if let Some(journey) = c.journey_mut(journey_id) {
                journey.itineraries.retain(|it| it.id != itinerary_id);
                if journey.selected_itinerary == Some(itinerary_id) {
                    journey.selected_itinerary = None;
                }
            }
        });
    }

    // ---- Segments ------------------------------------------------------------------

    pub fn add_segment(&self, journey_id: JourneyId, itinerary_id: ItineraryId) {
        self.collection.update(|c| {
            let id = SegmentId(c.id_generator.next_id());
            if let Some(journey) = c.journey_mut(journey_id) {
                if let Some(itinerary) = journey
                    .itineraries
                    .iter_mut()
                    .find(|it| it.id == itinerary_id)
                {
                    itinerary
                        .segments
                        .push(Segment::new(id, "New segment", TransportMode::Train));
                }
            }
        });
    }

    pub fn remove_segment(
        &self,
        journey_id: JourneyId,
        itinerary_id: ItineraryId,
        segment_id: SegmentId,
    ) {
        self.collection.update(|c| {
            if let Some(journey) = c.journey_mut(journey_id) {
                if let Some(itinerary) = journey
                    .itineraries
                    .iter_mut()
                    .find(|it| it.id == itinerary_id)
                {
                    itinerary.segments.retain(|s| s.id != segment_id);
                }
            }
        });
    }

    pub fn move_segment(
        &self,
        journey_id: JourneyId,
        itinerary_id: ItineraryId,
        index: usize,
        delta: isize,
    ) {
        self.collection.update(|c| {
            if let Some(journey) = c.journey_mut(journey_id) {
                if let Some(itinerary) = journey
                    .itineraries
                    .iter_mut()
                    .find(|it| it.id == itinerary_id)
                {
                    let new_index = index as isize + delta;
                    if new_index >= 0 && (new_index as usize) < itinerary.segments.len() {
                        itinerary.segments.swap(index, new_index as usize);
                    }
                }
            }
        });
    }

    // ---- Parameters ------------------------------------------------------------------

    pub fn reset_global_parameters(&self) {
        self.collection.update(|c| {
            c.global_parameters = OptimizationParameters::default();
        });
    }

    // ---- Data management -------------------------------------------------------------

    pub fn load_example_data(&self) {
        self.collection.set(example_collection());
        self.compare_set.set(Vec::new());
        let first = self.collection.get().journeys.first().map(|j| j.id);
        self.selected_journey.set(first);
        self.notify_info("Loaded illustrative example data.");
    }

    pub fn reset_all_data(&self) {
        self.collection.set(TravelCollection::default());
        self.compare_set.set(Vec::new());
        self.selected_journey.set(None);
        storage::remove(storage::STATE_KEY);
        self.notify_info("All data has been cleared.");
    }

    pub fn export_json(&self) -> String {
        serde_json::to_string_pretty(&self.collection.get()).unwrap_or_default()
    }

    pub fn import_json(&self, text: &str) {
        match serde_json::from_str::<TravelCollection>(text) {
            Ok(collection) => {
                let errors = validate_collection(&collection);
                if errors.is_empty() {
                    self.compare_set.set(Vec::new());
                    let first = collection.journeys.first().map(|j| j.id);
                    self.collection.set(collection);
                    self.selected_journey.set(first);
                    self.notify_info("Import successful.");
                } else {
                    self.notify_error(format!(
                        "Import rejected: {} validation error(s), e.g. {}",
                        errors.len(),
                        errors[0].path
                    ));
                }
            }
            Err(err) => self.notify_error(format!("Could not parse JSON file: {err}")),
        }
    }

    pub fn export_csv(&self) -> String {
        self.collection.with_untracked(|c| {
            let journeys: Vec<&Journey> = c.journeys.iter().collect();
            journeys_to_csv(&journeys)
        })
    }

    pub fn import_csv(&self, text: &str) {
        self.collection.update(|c| {
            let mut id_gen = c.id_generator.clone();
            match csv_to_journeys(text, &mut id_gen) {
                Ok(journeys) => {
                    let count = journeys.len();
                    c.journeys.extend(journeys);
                    c.id_generator = id_gen;
                    self.notify_info(format!("Imported {count} journey(s) from CSV."));
                }
                Err(errors) => {
                    self.notify_error(format!(
                        "CSV import failed: {} ({} more error(s) suppressed)",
                        errors[0],
                        errors.len().saturating_sub(1)
                    ));
                }
            }
        });
    }
}
