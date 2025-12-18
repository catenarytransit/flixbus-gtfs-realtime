use crate::client::FlixbusClient;
use crate::matcher::{MatchResult, match_ride};
use crate::models::TimetableRide;
use crate::models::TripUpdate as FlixTripUpdate;
use chrono::{Duration, Utc};
use futures::stream::{self, StreamExt};
use gtfs_realtime::TripUpdate;
use gtfs_realtime::VehiclePosition;
use gtfs_realtime::{FeedEntity, FeedHeader, FeedMessage};
use gtfs_structures::Gtfs;
use std::collections::HashSet;
use std::error::Error;
use std::sync::Arc;
use uuid::Uuid;
// use gtfs_realtime::trip_update::StopTimeUpdate; // Not needed if we use builder methods or struct literal, wait, we used struct literal in feed_builder

#[derive(Debug)]
pub struct FlixbusResponse {
    pub vehicle_positions: FeedMessage,
    pub trip_updates: FeedMessage,
}

pub struct Aggregator {
    client: Arc<FlixbusClient>,
    gtfs: Arc<Gtfs>,
}

impl Aggregator {
    pub fn new(client: FlixbusClient, gtfs: Gtfs) -> Self {
        Self {
            client: Arc::new(client),
            gtfs: Arc::new(gtfs),
        }
    }

    pub async fn fetch_all_live_data(
        &self,
        concurrency: usize,
    ) -> Result<FlixbusResponse, Box<dyn Error + Sync + Send>> {
        // 1. List all stops
        let stop_ids: Vec<Uuid> = self
            .gtfs
            .stops
            .values()
            .filter_map(|stop| Uuid::parse_str(&stop.id).ok())
            .collect();

        println!("Found {} valid stops in GTFS to query.", stop_ids.len());

        // 2. Step 1: Discover Ride IDs via Timetable/Departures
        let now = Utc::now();
        let to = now + Duration::hours(4);

        let client_ref = self.client.clone();

        let fetches = stream::iter(stop_ids)
            .map(|stop_id| {
                let client = client_ref.clone();
                async move {
                    // Fetch departures to get IDs
                    match client.fetch_departures(stop_id, now, to).await {
                        Ok(resp) => Some(resp.rides),
                        Err(_) => {
                            // eprintln!("Failed to fetch stop {}: {}", stop_id, e);
                            None
                        }
                    }
                }
            })
            .buffer_unordered(concurrency);

        let results: Vec<Option<Vec<TimetableRide>>> = fetches.collect().await;

        // 3. Deduplicate IDs
        let mut unique_ride_ids: HashSet<Uuid> = HashSet::new();
        for res_opt in results {
            if let Some(rides) = res_opt {
                for ride in rides {
                    unique_ride_ids.insert(ride.id);
                }
            }
        }

        println!(
            "Found {} unique ongoing/upcoming ride IDs. Fetching full details...",
            unique_ride_ids.len()
        );

        // 4. Step 2: Fetch Full Ride Details (TripUpdate)
        let ride_fetches = stream::iter(unique_ride_ids)
            .map(|ride_id| {
                let client = client_ref.clone();
                async move {
                    match client.fetch_ride(ride_id).await {
                        Ok(ride) => Some(ride),
                        Err(e) => {
                            eprintln!("Failed to fetch ride {}: {}", ride_id, e);
                            None
                        }
                    }
                }
            })
            .buffer_unordered(concurrency);

        let detailed_rides: Vec<Option<FlixTripUpdate>> = ride_fetches.collect().await;

        let mut success_count = 0;
        let mut vp_entities = Vec::new();
        let mut tu_entities = Vec::new();

        for ride_opt in detailed_rides {
            if let Some(flix_ride) = ride_opt {
                success_count += 1;
                // Match & Build
                if let Ok(Some(match_res)) = match_ride(&self.gtfs, &flix_ride) {
                    let (vp, tu) = self.build_entities(&match_res, &flix_ride);
                    if let Some(v) = vp {
                        vp_entities.push(v);
                    }
                    if let Some(t) = tu {
                        tu_entities.push(t);
                    }
                }
            }
        }

        println!("Successfully fetched {} detailed rides.", success_count);

        let timestamp = Utc::now().timestamp() as u64;

        Ok(FlixbusResponse {
            vehicle_positions: FeedMessage {
                header: FeedHeader {
                    gtfs_realtime_version: "2.0".to_string(),
                    incrementality: None,
                    timestamp: Some(timestamp),
                    feed_version: None,
                },
                entity: vp_entities,
            },
            trip_updates: FeedMessage {
                header: FeedHeader {
                    gtfs_realtime_version: "2.0".to_string(),
                    incrementality: None,
                    timestamp: Some(timestamp),
                    feed_version: None,
                },
                entity: tu_entities,
            },
        })
    }

    fn build_entities(
        &self,
        match_res: &MatchResult,
        flix_ride: &FlixTripUpdate,
    ) -> (Option<FeedEntity>, Option<FeedEntity>) {
        let trip_desc = gtfs_realtime::TripDescriptor {
            trip_id: Some(match_res.trip_id.clone()),
            start_date: Some(match_res.start_date.clone()),
            schedule_relationship: None,
            route_id: None,
            direction_id: None,
            start_time: None,
            modified_trip: None, // defaults
        };

        let vehicle_desc = flix_ride
            .vehicle
            .as_ref()
            .map(|v| gtfs_realtime::VehicleDescriptor {
                id: Some(v.id.to_string()),
                label: v.license_plate.clone(),
                license_plate: None,
                wheelchair_accessible: None,
            });

        // 1. VehiclePosition
        let mut vp_entity = None;
        let mut position = None;
        let mut current_stop_sequence = None;
        let mut current_status = None;
        let mut timestamp = Some(Utc::now().timestamp() as u64);

        if let Some(location) = &flix_ride.location {
            // Live data available
            position = Some(gtfs_realtime::Position {
                latitude: location.coordinates.latitude as f32,
                longitude: location.coordinates.longitude as f32,
                bearing: None,
                odometer: None,
                speed: None,
            });
            timestamp = location
                .updated_at
                .map(|t| t.timestamp() as u64)
                .or(timestamp);
        } else {
            // Fallback: Use next stop location
            if let Some(next_seq) = flix_ride.status.next_stop_sequence {
                if let Some(call) = flix_ride.calls.iter().find(|c| c.sequence == next_seq) {
                    position = Some(gtfs_realtime::Position {
                        latitude: call.stop.location.latitude as f32,
                        longitude: call.stop.location.longitude as f32,
                        bearing: None,
                        odometer: None,
                        speed: None,
                    });
                    current_stop_sequence = Some(next_seq);
                    current_status = Some(2); // IN_TRANSIT_TO
                }
            }
        }

        if let Some(pos) = position {
            vp_entity = Some(FeedEntity {
                id: format!("vp-{}", flix_ride.id),
                is_deleted: Some(false),
                vehicle: Some(VehiclePosition {
                    trip: Some(trip_desc.clone()),
                    vehicle: vehicle_desc.clone(),
                    position: Some(pos),
                    current_stop_sequence,
                    stop_id: None,
                    current_status,
                    timestamp,
                    congestion_level: None,
                    occupancy_status: None,
                    occupancy_percentage: None,
                    multi_carriage_details: Vec::new(),
                }),
                trip_update: None,
                alert: None,
                shape: None,
                stop: None,
                trip_modifications: None,
            });
        }

        // 2. TripUpdate
        let stop_time_updates: Vec<gtfs_realtime::trip_update::StopTimeUpdate> = flix_ride
            .calls
            .iter()
            .map(|c| {
                let arrival =
                    c.arrival
                        .as_ref()
                        .map(|a| gtfs_realtime::trip_update::StopTimeEvent {
                            time: Some(a.scheduled.timestamp()),
                            delay: None,
                            uncertainty: None,
                            scheduled_time: None,
                        });
                let departure =
                    c.departure
                        .as_ref()
                        .map(|d| gtfs_realtime::trip_update::StopTimeEvent {
                            time: Some(d.scheduled.timestamp()),
                            delay: None,
                            uncertainty: None,
                            scheduled_time: None,
                        });

                gtfs_realtime::trip_update::StopTimeUpdate {
                    stop_sequence: Some(c.sequence),
                    stop_id: Some(c.stop.id.to_string()),
                    arrival,
                    departure,
                    schedule_relationship: None,
                    stop_time_properties: None,
                    departure_occupancy_status: None,
                }
            })
            .collect();

        let tu_entity = Some(FeedEntity {
            id: format!("tu-{}", flix_ride.id),
            is_deleted: Some(false),
            trip_update: Some(TripUpdate {
                trip: trip_desc,
                vehicle: vehicle_desc,
                stop_time_update: stop_time_updates,
                timestamp: Some(Utc::now().timestamp() as u64),
                delay: None,
                trip_properties: None,
            }),
            vehicle: None,
            alert: None,
            shape: None,
            stop: None,
            trip_modifications: None,
        });

        (vp_entity, tu_entity)
    }
}
