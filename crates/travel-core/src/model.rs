//! Core, serializable data model for the travel optimizer.
//!
//! Hierarchy: [`TravelCollection`] -> [`Journey`] -> [`Itinerary`] -> [`Segment`].

use serde::{Deserialize, Serialize};
use std::fmt;

/// A stable numeric identifier, unique within a [`TravelCollection`].
///
/// IDs are assigned once (by [`IdGenerator`]) and never reused or renumbered, so that UI
/// state (selection, sort order, etc.) stays stable across edits.
pub type Id = u64;

macro_rules! id_newtype {
    ($name:ident) => {
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(pub Id);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }

        impl From<Id> for $name {
            fn from(id: Id) -> Self {
                $name(id)
            }
        }
    };
}

id_newtype!(JourneyId);
id_newtype!(ItineraryId);
id_newtype!(SegmentId);
id_newtype!(AdditionalCostId);
id_newtype!(RiskId);

/// Monotonic ID allocator, persisted alongside the collection so that freshly created
/// entities never collide with previously deleted ones.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IdGenerator {
    next: Id,
}

impl Default for IdGenerator {
    fn default() -> Self {
        IdGenerator { next: 1 }
    }
}

impl IdGenerator {
    pub fn next_id(&mut self) -> Id {
        let id = self.next;
        self.next += 1;
        id
    }
}

/// A mode of transport (or non-movement activity) for a single [`Segment`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TransportMode {
    Train,
    Plane,
    CarDriver,
    CarPassenger,
    Bus,
    Ferry,
    Walking,
    Waiting,
    AirportSecurity,
    Transfer,
    Other,
}

impl TransportMode {
    pub const ALL: [TransportMode; 11] = [
        TransportMode::Train,
        TransportMode::Plane,
        TransportMode::CarDriver,
        TransportMode::CarPassenger,
        TransportMode::Bus,
        TransportMode::Ferry,
        TransportMode::Walking,
        TransportMode::Waiting,
        TransportMode::AirportSecurity,
        TransportMode::Transfer,
        TransportMode::Other,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            TransportMode::Train => "Train",
            TransportMode::Plane => "Plane",
            TransportMode::CarDriver => "Car (driver)",
            TransportMode::CarPassenger => "Car (passenger)",
            TransportMode::Bus => "Bus",
            TransportMode::Ferry => "Ferry",
            TransportMode::Walking => "Walking",
            TransportMode::Waiting => "Waiting",
            TransportMode::AirportSecurity => "Airport security",
            TransportMode::Transfer => "Transfer",
            TransportMode::Other => "Other",
        }
    }

    /// Parses a mode from its display label (case-insensitive) or its Rust variant name
    /// (e.g. `"CarDriver"`), for CSV import and other text-based round trips.
    pub fn parse_label(s: &str) -> Option<TransportMode> {
        let normalized = s.trim().to_lowercase();
        TransportMode::ALL.into_iter().find(|mode| {
            mode.label().to_lowercase() == normalized
                || format!("{mode:?}").to_lowercase() == normalized
        })
    }
}

impl fmt::Display for TransportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label())
    }
}

/// Per-mode subjective time penalty factors (`w_i` in the generalized cost formula).
///
/// A factor of `0` means the user does not consider that time lost at all; `1` is the
/// standard value of time; higher values represent modes the user finds more taxing per
/// hour (e.g. waiting, security lines).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PenaltyFactors {
    pub train: f64,
    pub plane: f64,
    pub car_driver: f64,
    pub car_passenger: f64,
    pub bus: f64,
    pub ferry: f64,
    pub walking: f64,
    pub waiting: f64,
    pub airport_security: f64,
    pub transfer: f64,
    pub other: f64,
}

impl Default for PenaltyFactors {
    fn default() -> Self {
        PenaltyFactors {
            train: 0.5,
            plane: 0.8,
            car_driver: 1.0,
            car_passenger: 0.6,
            bus: 0.8,
            ferry: 0.5,
            walking: 1.0,
            waiting: 1.2,
            airport_security: 1.5,
            transfer: 1.5,
            other: 1.0,
        }
    }
}

impl PenaltyFactors {
    pub fn get(&self, mode: TransportMode) -> f64 {
        match mode {
            TransportMode::Train => self.train,
            TransportMode::Plane => self.plane,
            TransportMode::CarDriver => self.car_driver,
            TransportMode::CarPassenger => self.car_passenger,
            TransportMode::Bus => self.bus,
            TransportMode::Ferry => self.ferry,
            TransportMode::Walking => self.walking,
            TransportMode::Waiting => self.waiting,
            TransportMode::AirportSecurity => self.airport_security,
            TransportMode::Transfer => self.transfer,
            TransportMode::Other => self.other,
        }
    }

    pub fn set(&mut self, mode: TransportMode, value: f64) {
        match mode {
            TransportMode::Train => self.train = value,
            TransportMode::Plane => self.plane = value,
            TransportMode::CarDriver => self.car_driver = value,
            TransportMode::CarPassenger => self.car_passenger = value,
            TransportMode::Bus => self.bus = value,
            TransportMode::Ferry => self.ferry = value,
            TransportMode::Walking => self.walking = value,
            TransportMode::Waiting => self.waiting = value,
            TransportMode::AirportSecurity => self.airport_security = value,
            TransportMode::Transfer => self.transfer = value,
            TransportMode::Other => self.other = value,
        }
    }
}

/// Sparse per-mode overrides, used for journey-specific parameter overrides so only the
/// fields the user actually changed need to be stored.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PartialPenaltyFactors {
    pub train: Option<f64>,
    pub plane: Option<f64>,
    pub car_driver: Option<f64>,
    pub car_passenger: Option<f64>,
    pub bus: Option<f64>,
    pub ferry: Option<f64>,
    pub walking: Option<f64>,
    pub waiting: Option<f64>,
    pub airport_security: Option<f64>,
    pub transfer: Option<f64>,
    pub other: Option<f64>,
}

impl PartialPenaltyFactors {
    pub fn get(&self, mode: TransportMode) -> Option<f64> {
        match mode {
            TransportMode::Train => self.train,
            TransportMode::Plane => self.plane,
            TransportMode::CarDriver => self.car_driver,
            TransportMode::CarPassenger => self.car_passenger,
            TransportMode::Bus => self.bus,
            TransportMode::Ferry => self.ferry,
            TransportMode::Walking => self.walking,
            TransportMode::Waiting => self.waiting,
            TransportMode::AirportSecurity => self.airport_security,
            TransportMode::Transfer => self.transfer,
            TransportMode::Other => self.other,
        }
    }

    /// Returns a full [`PenaltyFactors`] with every `Some` override applied on top of `base`.
    pub fn apply_to(&self, base: &PenaltyFactors) -> PenaltyFactors {
        let mut result = base.clone();
        for mode in TransportMode::ALL {
            if let Some(v) = self.get(mode) {
                result.set(mode, v);
            }
        }
        result
    }
}

/// Global (or journey-override) optimization parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptimizationParameters {
    /// `lambda`: monetary value of time, in EUR/hour.
    pub value_of_time: f64,
    /// `w_i` per transport mode.
    pub penalties: PenaltyFactors,
    /// Multiplier applied to the weighted duration of segments flagged as overnight.
    pub overnight_multiplier: f64,
    /// Whether the connection-risk term `R(r)` is included in the generalized cost.
    pub include_risk: bool,
}

impl Default for OptimizationParameters {
    fn default() -> Self {
        OptimizationParameters {
            value_of_time: 30.0,
            penalties: PenaltyFactors::default(),
            overnight_multiplier: 2.0,
            include_risk: true,
        }
    }
}

/// Sparse journey-level override of the global [`OptimizationParameters`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ParameterOverrides {
    pub value_of_time: Option<f64>,
    pub penalties: PartialPenaltyFactors,
    pub overnight_multiplier: Option<f64>,
    pub include_risk: Option<bool>,
}

impl ParameterOverrides {
    pub fn is_empty(&self) -> bool {
        self.value_of_time.is_none()
            && self.overnight_multiplier.is_none()
            && self.include_risk.is_none()
            && self.penalties == PartialPenaltyFactors::default()
    }

    /// Resolves the effective parameters for a journey, applying any overrides on top of the
    /// global defaults.
    pub fn effective(&self, global: &OptimizationParameters) -> OptimizationParameters {
        OptimizationParameters {
            value_of_time: self.value_of_time.unwrap_or(global.value_of_time),
            penalties: self.penalties.apply_to(&global.penalties),
            overnight_multiplier: self
                .overnight_multiplier
                .unwrap_or(global.overnight_multiplier),
            include_risk: self.include_risk.unwrap_or(global.include_risk),
        }
    }
}

/// A single travel activity or waiting period within an itinerary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    pub id: SegmentId,
    pub name: String,
    pub mode: TransportMode,
    pub origin: Option<String>,
    pub destination: Option<String>,
    /// Duration in hours. Authoritative for cost calculations; `departure`/`arrival` are
    /// optional, informational cross-checks (and feed [`crate::cost::itinerary_actual_duration_hours`]
    /// when present on every segment).
    pub duration_hours: f64,
    pub cost_eur: f64,
    /// Naive local timestamp, `YYYY-MM-DDTHH:MM`.
    pub departure: Option<String>,
    /// Naive local timestamp, `YYYY-MM-DDTHH:MM`.
    pub arrival: Option<String>,
    /// Per-segment override of the mode's default time penalty factor.
    pub penalty_override: Option<f64>,
    /// Whether this segment happens overnight; its weighted duration is scaled by the
    /// overnight multiplier.
    pub overnight: bool,
    pub notes: String,
}

impl Segment {
    pub fn new(id: SegmentId, name: impl Into<String>, mode: TransportMode) -> Self {
        Segment {
            id,
            name: name.into(),
            mode,
            origin: None,
            destination: None,
            duration_hours: 0.0,
            cost_eur: 0.0,
            departure: None,
            arrival: None,
            penalty_override: None,
            overnight: false,
            notes: String::new(),
        }
    }

    pub fn effective_penalty(&self, penalties: &PenaltyFactors) -> f64 {
        self.penalty_override
            .unwrap_or_else(|| penalties.get(self.mode))
    }

    /// A copy of this segment with a freshly allocated ID.
    pub fn duplicate(&self, id_generator: &mut IdGenerator) -> Segment {
        Segment {
            id: SegmentId(id_generator.next_id()),
            ..self.clone()
        }
    }
}

/// Category of an itinerary-level additional cost (not tied to a single segment).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AdditionalCostCategory {
    Baggage,
    Parking,
    Fuel,
    Tolls,
    Accommodation,
    BookingFee,
    Other,
}

impl AdditionalCostCategory {
    pub const ALL: [AdditionalCostCategory; 7] = [
        AdditionalCostCategory::Baggage,
        AdditionalCostCategory::Parking,
        AdditionalCostCategory::Fuel,
        AdditionalCostCategory::Tolls,
        AdditionalCostCategory::Accommodation,
        AdditionalCostCategory::BookingFee,
        AdditionalCostCategory::Other,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            AdditionalCostCategory::Baggage => "Baggage",
            AdditionalCostCategory::Parking => "Parking",
            AdditionalCostCategory::Fuel => "Fuel",
            AdditionalCostCategory::Tolls => "Tolls",
            AdditionalCostCategory::Accommodation => "Accommodation",
            AdditionalCostCategory::BookingFee => "Booking fee",
            AdditionalCostCategory::Other => "Other",
        }
    }
}

impl fmt::Display for AdditionalCostCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdditionalCost {
    pub id: AdditionalCostId,
    pub label: String,
    pub category: AdditionalCostCategory,
    pub amount_eur: f64,
}

impl AdditionalCost {
    pub fn duplicate(&self, id_generator: &mut IdGenerator) -> AdditionalCost {
        AdditionalCost {
            id: AdditionalCostId(id_generator.next_id()),
            ..self.clone()
        }
    }
}

/// A possible connection failure (missed transfer, delay, cancellation) that can be
/// attached to an itinerary. Contributes `p_j * (C_recovery_j + lambda * T_delay_j)` to the
/// risk term `R(r)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConnectionRisk {
    pub id: RiskId,
    pub label: String,
    /// Probability of this risk materializing, in `[0, 1]`.
    pub probability: f64,
    /// Expected extra monetary cost if it materializes (rebooking, hotel, etc.).
    pub recovery_cost_eur: f64,
    /// Expected extra delay, in hours, if it materializes.
    pub delay_hours: f64,
}

impl ConnectionRisk {
    pub fn duplicate(&self, id_generator: &mut IdGenerator) -> ConnectionRisk {
        ConnectionRisk {
            id: RiskId(id_generator.next_id()),
            ..self.clone()
        }
    }
}

/// One possible way of completing a [`Journey`]: an ordered sequence of segments plus any
/// additional lump-sum costs and connection risks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Itinerary {
    pub id: ItineraryId,
    pub name: String,
    pub segments: Vec<Segment>,
    pub additional_costs: Vec<AdditionalCost>,
    pub risks: Vec<ConnectionRisk>,
    pub notes: String,
}

impl Itinerary {
    pub fn new(id: ItineraryId, name: impl Into<String>) -> Self {
        Itinerary {
            id,
            name: name.into(),
            segments: Vec::new(),
            additional_costs: Vec::new(),
            risks: Vec::new(),
            notes: String::new(),
        }
    }

    /// A deep copy of this itinerary (and all its segments, additional costs and risks),
    /// with freshly allocated IDs throughout, and `" (copy)"` appended to the name.
    pub fn duplicate(&self, id_generator: &mut IdGenerator) -> Itinerary {
        Itinerary {
            id: ItineraryId(id_generator.next_id()),
            name: format!("{} (copy)", self.name),
            segments: self
                .segments
                .iter()
                .map(|s| s.duplicate(id_generator))
                .collect(),
            additional_costs: self
                .additional_costs
                .iter()
                .map(|c| c.duplicate(id_generator))
                .collect(),
            risks: self
                .risks
                .iter()
                .map(|r| r.duplicate(id_generator))
                .collect(),
            notes: self.notes.clone(),
        }
    }
}

/// Whether a journey is a one-way trip, or one leg of an outbound/return pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum JourneyDirection {
    #[default]
    OneWay,
    Outbound,
    Return,
}

/// Travel between a given origin and destination, with one or more candidate itineraries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Journey {
    pub id: JourneyId,
    pub name: String,
    pub origin: String,
    pub destination: String,
    /// Naive date, `YYYY-MM-DD`, optional.
    pub date: Option<String>,
    pub direction: JourneyDirection,
    pub itineraries: Vec<Itinerary>,
    /// Which itinerary the user has manually picked, if any (distinct from the
    /// cost-optimal one, which is computed).
    pub selected_itinerary: Option<ItineraryId>,
    pub parameter_overrides: ParameterOverrides,
    /// Number of times per year this journey recurs, for annualized statistics.
    pub frequency_per_year: Option<f64>,
    pub notes: String,
}

impl Journey {
    pub fn new(id: JourneyId, name: impl Into<String>) -> Self {
        Journey {
            id,
            name: name.into(),
            origin: String::new(),
            destination: String::new(),
            date: None,
            direction: JourneyDirection::OneWay,
            itineraries: Vec::new(),
            selected_itinerary: None,
            parameter_overrides: ParameterOverrides::default(),
            frequency_per_year: None,
            notes: String::new(),
        }
    }

    pub fn itinerary(&self, id: ItineraryId) -> Option<&Itinerary> {
        self.itineraries.iter().find(|it| it.id == id)
    }

    /// A deep copy of this journey (and all its itineraries), with freshly allocated IDs
    /// throughout, and `" (copy)"` appended to the name. The copy's `selected_itinerary`, if
    /// any, is remapped to the corresponding duplicated itinerary.
    pub fn duplicate(&self, id_generator: &mut IdGenerator) -> Journey {
        let new_id = JourneyId(id_generator.next_id());
        let itineraries: Vec<Itinerary> = self
            .itineraries
            .iter()
            .map(|it| it.duplicate(id_generator))
            .collect();
        let selected_itinerary = self
            .selected_itinerary
            .and_then(|old_id| self.itineraries.iter().position(|it| it.id == old_id))
            .and_then(|idx| itineraries.get(idx))
            .map(|it| it.id);

        Journey {
            id: new_id,
            name: format!("{} (copy)", self.name),
            origin: self.origin.clone(),
            destination: self.destination.clone(),
            date: self.date.clone(),
            direction: self.direction,
            itineraries,
            selected_itinerary,
            parameter_overrides: self.parameter_overrides.clone(),
            frequency_per_year: self.frequency_per_year,
            notes: self.notes.clone(),
        }
    }
}

/// Current on-disk/localStorage schema version. Bump whenever the serialized shape of
/// [`TravelCollection`] changes in a way that requires migration.
pub const SCHEMA_VERSION: u32 = 1;

/// Root application state: the full set of journeys plus global parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TravelCollection {
    pub schema_version: u32,
    pub journeys: Vec<Journey>,
    pub global_parameters: OptimizationParameters,
    pub id_generator: IdGenerator,
}

impl Default for TravelCollection {
    fn default() -> Self {
        TravelCollection {
            schema_version: SCHEMA_VERSION,
            journeys: Vec::new(),
            global_parameters: OptimizationParameters::default(),
            id_generator: IdGenerator::default(),
        }
    }
}

impl TravelCollection {
    pub fn journey(&self, id: JourneyId) -> Option<&Journey> {
        self.journeys.iter().find(|j| j.id == id)
    }

    pub fn journey_mut(&mut self, id: JourneyId) -> Option<&mut Journey> {
        self.journeys.iter_mut().find(|j| j.id == id)
    }

    /// Effective parameters for a given journey (global defaults with its overrides applied).
    pub fn effective_parameters(&self, journey: &Journey) -> OptimizationParameters {
        journey
            .parameter_overrides
            .effective(&self.global_parameters)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_generator_never_repeats() {
        let mut id_gen = IdGenerator::default();
        let a = id_gen.next_id();
        let b = id_gen.next_id();
        assert_ne!(a, b);
        assert_eq!(a, 1);
        assert_eq!(b, 2);
    }

    #[test]
    fn partial_penalty_overrides_apply_on_top_of_base() {
        let base = PenaltyFactors::default();
        let overrides = PartialPenaltyFactors {
            train: Some(0.1),
            ..Default::default()
        };
        let merged = overrides.apply_to(&base);
        assert_eq!(merged.train, 0.1);
        assert_eq!(merged.plane, base.plane);
    }

    #[test]
    fn journey_overrides_resolve_against_global_defaults() {
        let global = OptimizationParameters::default();
        let overrides = ParameterOverrides {
            value_of_time: Some(50.0),
            ..Default::default()
        };
        let effective = overrides.effective(&global);
        assert_eq!(effective.value_of_time, 50.0);
        assert_eq!(effective.overnight_multiplier, global.overnight_multiplier);
    }

    #[test]
    fn empty_overrides_round_trip_through_json() {
        let overrides = ParameterOverrides::default();
        assert!(overrides.is_empty());
        let json = serde_json::to_string(&overrides).unwrap();
        let back: ParameterOverrides = serde_json::from_str(&json).unwrap();
        assert_eq!(overrides, back);
    }

    #[test]
    fn default_collection_serializes_round_trip() {
        let collection = TravelCollection::default();
        let json = serde_json::to_string(&collection).unwrap();
        let back: TravelCollection = serde_json::from_str(&json).unwrap();
        assert_eq!(collection, back);
    }

    #[test]
    fn duplicating_an_itinerary_gives_fresh_ids_to_everything() {
        let mut id_gen = IdGenerator::default();
        let mut original = Itinerary::new(ItineraryId(id_gen.next_id()), "Plan A");
        original.segments.push(Segment::new(
            SegmentId(id_gen.next_id()),
            "Leg",
            TransportMode::Train,
        ));
        original.additional_costs.push(AdditionalCost {
            id: AdditionalCostId(id_gen.next_id()),
            label: "Bag".into(),
            category: AdditionalCostCategory::Baggage,
            amount_eur: 10.0,
        });
        original.risks.push(ConnectionRisk {
            id: RiskId(id_gen.next_id()),
            label: "Risk".into(),
            probability: 0.1,
            recovery_cost_eur: 5.0,
            delay_hours: 1.0,
        });

        let copy = original.duplicate(&mut id_gen);
        assert_ne!(copy.id, original.id);
        assert_eq!(copy.name, "Plan A (copy)");
        assert_ne!(copy.segments[0].id, original.segments[0].id);
        assert_eq!(copy.segments[0].name, original.segments[0].name);
        assert_ne!(copy.additional_costs[0].id, original.additional_costs[0].id);
        assert_ne!(copy.risks[0].id, original.risks[0].id);
    }

    #[test]
    fn duplicating_a_journey_remaps_selected_itinerary() {
        let mut id_gen = IdGenerator::default();
        let mut journey = Journey::new(JourneyId(id_gen.next_id()), "Trip");
        let it_a = Itinerary::new(ItineraryId(id_gen.next_id()), "A");
        let it_b = Itinerary::new(ItineraryId(id_gen.next_id()), "B");
        let it_b_id = it_b.id;
        journey.itineraries.push(it_a);
        journey.itineraries.push(it_b);
        journey.selected_itinerary = Some(it_b_id);

        let copy = journey.duplicate(&mut id_gen);
        assert_ne!(copy.id, journey.id);
        assert_eq!(copy.itineraries.len(), 2);
        let selected = copy.selected_itinerary.unwrap();
        assert_eq!(selected, copy.itineraries[1].id);
        assert_ne!(selected, it_b_id);
    }
}
