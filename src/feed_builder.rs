use crate::matcher::MatchResult;
use crate::models::TripUpdate as FlixTripUpdate;
use chrono::Utc;
use gtfs_realtime::FeedEntity;
use gtfs_realtime::FeedMessage;
use gtfs_realtime::TripDescriptor;
use gtfs_realtime::TripUpdate;
use gtfs_realtime::VehicleDescriptor;
use gtfs_realtime::trip_update::StopTimeEvent;
use gtfs_realtime::trip_update::StopTimeUpdate;
// use std::time::SystemTime;

pub fn build_feed(matches: Vec<(MatchResult, FlixTripUpdate)>) -> FeedMessage {
    let mut entities = Vec::new();

    for (match_res, flix_ride) in matches {
        let mut stop_time_updates = Vec::new();

        for call in flix_ride.calls {
            let mut arrival = None;
            if let Some(arr) = call.arrival {
                arrival = Some(StopTimeEvent {
                    delay: None, // Could calculate delay if we have scheduled vs actual
                    time: Some(arr.scheduled.timestamp()),
                    uncertainty: None,
                    scheduled_time: None,
                });
            }

            let mut departure = None;
            if let Some(dep) = call.departure {
                departure = Some(StopTimeEvent {
                    delay: None,
                    time: Some(dep.scheduled.timestamp()),
                    uncertainty: None,
                    scheduled_time: None,
                });
            }

            // If we have deviation, we might want to populate delay field instead of time?
            // GTFS-RT spec says: supply `time` OR `delay`. preferred `delay`.
            // But we have `scheduled` timestamp which includes deviation?
            // Schema says: `scheduled: DateTime<Utc>`. `deviation: Option<Deviation>`.
            // If deviation exists, `scheduled` might be the UPDATED scheduled time?
            // "scheduled_timestamp" usually means the ORIGINAL schedule.
            // But the API naming is tricky.
            // For now, let's just use `time` as the absolute time provided.

            stop_time_updates.push(StopTimeUpdate {
                stop_sequence: Some(call.sequence),
                stop_id: Some(call.stop.id.to_string()),
                arrival,
                departure,
                schedule_relationship: None,
                ..Default::default()
            });
        }

        let trip_update = TripUpdate {
            trip: TripDescriptor {
                trip_id: Some(match_res.trip_id),
                route_id: None, // Can be populated if known, but not strictly required if trip_id is unique
                direction_id: None,
                start_time: None, // HH:MM:SS
                start_date: Some(match_res.start_date),
                schedule_relationship: None,
                ..Default::default()
            },
            vehicle: flix_ride.vehicle.as_ref().map(|v| VehicleDescriptor {
                id: Some(v.id.to_string()),
                label: v.license_plate.clone(),
                license_plate: None,
                ..Default::default()
            }),
            stop_time_update: stop_time_updates,
            timestamp: Some(Utc::now().timestamp() as u64),
            delay: None,
            ..Default::default()
        };

        let entity = FeedEntity {
            id: flix_ride.id.to_string(),
            is_deleted: Some(false),
            trip_update: Some(trip_update),
            vehicle: None,
            alert: None,
            ..Default::default()
        };

        entities.push(entity);
    }

    FeedMessage {
        header: gtfs_realtime::FeedHeader {
            gtfs_realtime_version: "2.0".to_string(),
            incrementality: None,
            timestamp: Some(Utc::now().timestamp() as u64),
            feed_version: None,
        },
        entity: entities,
    }
}
