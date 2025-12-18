use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// Shared Structs

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Coordinates {
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct City {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Brand {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Vehicle {
    pub id: Uuid,
    pub license_plate: Option<String>,
    #[serde(rename = "type")]
    pub vehicle_type: String,
}

// Deviation is mostly shared but TripUpdate has `deviation_type` and `deviation_class` as specific strings
// In Departures it is also strings.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Deviation {
    pub deviation_timestamp: Option<DateTime<Utc>>,
    pub deviation_seconds: Option<i32>,
    pub reason: Option<String>,
    pub deviation_class: Option<String>, // e.g., "LATE", "EARLY", "ON_TIME"
    pub deviation_type: Option<String>,  // e.g., "ESTIMATED", "ACTUAL"
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Line {
    pub code: String,
    pub direction: String,
    pub name: String,
    pub trip_number: u32,
    pub means_of_transport: String, // e.g., "BUS"
    pub brand: Option<Brand>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Stop {
    pub id: Uuid,
    #[serde(rename = "type")]
    pub stop_type: String,
    pub timezone: String,
    pub name: String,
    pub description: Option<String>,
    pub city: City,
    pub code: String,
    pub location: Coordinates,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PlatformInfo {
    pub planned: Option<String>,
    pub actual: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StopEvent {
    pub scheduled: DateTime<Utc>,
    pub deviation: Option<Deviation>,
    // Platform formats differ slightly, unify or genericize?
    // In TripUpdate: PlatformInfo struct. In Departures: Option<String>.
    // Let's use serde_json::Value or specific types for specific parent structs.
    // Actually, let's redefine generic StopEvent and use specific ones if needed.
    // Or just make platform optional PlatformInfo or String? No, types must match.
    // We will define separate StopEvents for Ride and TripUpdate if they strictly differ.
    // TripUpdate: platform is PlatformInfo.
    // Departures: platform is Option<String>.
    // We'll keep them separate to be safe mostly, or relax typing.
    // For now, let's separate `RideStopEvent` and `TripStopEvent`.
}

// --- Specific to Departures/Timetable API --
#[derive(Debug, Serialize, Deserialize)]
pub struct TimetableResponse {
    pub rides: Vec<TimetableRide>,
    pub station: Station,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Station {
    pub id: Uuid,
    pub name: String,
    pub timezone: String,
    pub description: String,
    pub coordinates: Coordinates,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TimetableRide {
    pub id: Uuid,
    pub status: TimetableRideStatus,
    pub platform: Option<String>,
    pub line: Line,
    pub location: Option<serde_json::Value>,
    pub calls: Vec<TimetableCall>,
    pub vehicle: Option<Vehicle>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TimetableRideStatus {
    pub segment: Option<serde_json::Value>,
    pub next_stop_sequence: Option<u32>,
    pub has_arrived_at_next_stop: Option<bool>,
    pub progress: Option<String>,
    pub deviation: Option<Deviation>,
    pub scheduled_timestamp: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TimetableCall {
    pub sequence: u32,
    pub stop: Stop,
    pub arrival: Option<TimetableStopEvent>,
    pub departure: Option<TimetableStopEvent>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TimetableStopEvent {
    pub scheduled: Option<DateTime<Utc>>,
    pub deviation: Option<Deviation>,
    pub platform: Option<String>,
}

// --- Specific to Ride/Track API ---

#[derive(Debug, Serialize, Deserialize)]
pub struct TripUpdate {
    pub id: Uuid,
    pub status: TripStatus,
    pub platform: Option<String>, // The schema example had this.
    pub line: Line,
    pub location: Option<Location>,
    pub calls: Vec<TripCall>,
    pub vehicle: Option<Vehicle>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TripStatus {
    pub segment: Option<u32>,
    pub next_stop_sequence: Option<u32>,
    pub has_arrived_at_next_stop: Option<bool>,
    pub progress: Option<String>, // e.g., "IN_PROGRESS" - different type than Timetable!
    pub deviation: Option<Deviation>,
    pub scheduled_timestamp: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Location {
    pub coordinates: Coordinates,
    pub updated_at: Option<DateTime<Utc>>,
    pub speed_category: String, // e.g., "FAST"
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TripCall {
    pub sequence: u32,
    pub stop: Stop,
    pub arrival: Option<TripStopEvent>,
    pub departure: Option<TripStopEvent>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TripStopEvent {
    pub scheduled: DateTime<Utc>,
    pub deviation: Option<Deviation>,
    pub platform: Option<PlatformInfo>,
}

impl From<TimetableRide> for TripUpdate {
    fn from(ride: TimetableRide) -> Self {
        TripUpdate {
            id: ride.id,
            status: TripStatus {
                segment: Some(0),
                next_stop_sequence: ride.status.next_stop_sequence.or(Some(0)),
                has_arrived_at_next_stop: ride.status.has_arrived_at_next_stop.or(Some(false)),
                progress: Some("UNKNOWN".to_string()), // Not present in TimetableRide
                deviation: ride.status.deviation,
                // If scheduled_timestamp is missing, what do we do?
                // TripStatus needs it as Option<DateTime<Utc>>? In TripStatus definition it is Option.
                // In my models.rs (line 157) it IS Option.
                // So I just need to pass it through.
                scheduled_timestamp: ride.status.scheduled_timestamp,
            },
            platform: ride.platform.clone(),
            line: ride.line,
            location: ride.location.and_then(|v| serde_json::from_value(v).ok()),
            /*
            // Previous mock logic removed:
            location: Location {
                coordinates: Coordinates {
                    latitude: 0.0,
                    longitude: 0.0,
                },
                updated_at: Some(Utc::now()),
                speed_category: "UNKNOWN".to_string(),
            },
            */
            calls: ride
                .calls
                .into_iter()
                .map(|c| {
                    TripCall {
                        sequence: c.sequence,
                        stop: c.stop,
                        arrival: c.arrival.map(|a| TripStopEvent {
                            // TripStopEvent requires strict DateTime<Utc>.
                            // If API returns null, we can't create a valid StopTimeUpdate event easily without time.
                            // We might handle this by skipping the event or using Unix Epoch?
                            // Better to fix TripStopEvent to also be Option?
                            // But GTFS-RT needs a time.
                            // Let's use Utc::now() as fallback fallback or 0?
                            // Or maybe we just unwrap_or_default() (which is 1970).
                            scheduled: a.scheduled.unwrap_or_else(|| Utc::now()),
                            deviation: a.deviation,
                            platform: Some(PlatformInfo {
                                planned: a.platform, // TimetableStopEvent platform is Option<String>
                                actual: None,
                            }),
                        }),
                        departure: c.departure.map(|d| TripStopEvent {
                            scheduled: d.scheduled.unwrap_or_else(|| Utc::now()),
                            deviation: d.deviation,
                            platform: Some(PlatformInfo {
                                planned: d.platform,
                                actual: None,
                            }),
                        }),
                    }
                })
                .collect(),
            vehicle: ride.vehicle,
        }
    }
}
