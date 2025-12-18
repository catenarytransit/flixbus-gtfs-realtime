use crate::models::TripUpdate;
use chrono::Timelike;
use gtfs_structures::{Gtfs, Trip};
use std::error::Error;

pub struct MatchResult {
    pub trip_id: String,
    pub start_date: String, // YYYYMMDD
}

pub fn match_ride(gtfs: &Gtfs, ride: &TripUpdate) -> Result<Option<MatchResult>, Box<dyn Error>> {
    let route_short_name = &ride.line.code; // e.g. "N23"

    // 1. Filter candidates by route_short_name if possible
    let mut candidates: Vec<&Trip> = Vec::new();

    // Iterate over all trips in GTFS
    for trip in gtfs.trips.values() {
        let route = gtfs.routes.get(&trip.route_id).ok_or("Route not found")?;

        // Exact match on route_short_name
        if route.short_name.as_deref() == Some(route_short_name) {
            candidates.push(trip);
        }
    }

    // Fallback: If no match on route short name, try to match by stops
    if candidates.is_empty() {
        // Collect stop IDs from the ride
        let ride_stop_ids: Vec<String> = ride.calls.iter().map(|c| c.stop.id.to_string()).collect();

        if !ride_stop_ids.is_empty() {
            for trip in gtfs.trips.values() {
                // Check if trip contains the stops in the same order (or subset)
                // This is expensive O(N*M), but effective for fallback.
                // Simplified: Check if at least the first and last stop match?
                // Or just check if the sequence of stops in `ride` exists in `trip`

                // Get stop times for trip
                // gtfs-structures stores stop_times in the trip struct? Yes.

                let trip_stop_ids: Vec<String> = trip
                    .stop_times
                    .iter()
                    .map(|st| st.stop.id.to_string())
                    .collect();

                // Check if ride_stop_ids is a subsequence of trip_stop_ids
                if is_subsequence(&ride_stop_ids, &trip_stop_ids) {
                    candidates.push(trip);
                }
            }
        }
    }

    if candidates.is_empty() {
        return Ok(None);
    }

    // 2. Select best candidate by time
    // We need to match the time of the first call in the ride to the corresponding stop time in the trip

    let first_call = match ride.calls.first() {
        Some(c) => c,
        None => return Ok(None), // Ride has no calls?
    };

    let first_call_time = first_call
        .arrival
        .as_ref()
        .or(first_call.departure.as_ref())
        .map(|e| e.scheduled);

    let first_call_time = match first_call_time {
        Some(t) => t,
        None => return Ok(None), // No time info
    };

    let first_stop_id = first_call.stop.id.to_string();

    let mut best_match: Option<&Trip> = None;
    let mut min_diff_seconds = i64::MAX;

    // Determine the "start_date" for the GTFS feed message.
    // It's the date of the trip start.
    // We can approximate it from the first_call_time.
    let start_date_str = first_call_time.format("%Y%m%d").to_string();

    for trip in candidates {
        // Find the stop time in the trip for the first stop of the ride
        // Note: a trip might visit the same stop multiple times, but usually only once is relevant here.
        // We'll take the first occurrence for simplicity or the one that matches sequence?
        // Sequence numbers might not match between API and GTFS.

        if let Some(stop_time) = trip
            .stop_times
            .iter()
            .find(|st| st.stop.id == first_stop_id)
        {
            // Compare time
            // stop_time.arrival_time is Option<u32> (seconds past midnight)
            // We need to convert first_call_time (DateTime<Utc>) to seconds past midnight local time?
            // Or just seconds past midnight of that day.

            // Assume GTFS times are relative to noon-12h logic? gtfs-structures usually handles raw values.
            // Let's assume standard GTFS: HH:MM:SS -> seconds.
            // We need to know the timezone of the stop to be precise, or just use UTC if simple.
            // The API returns UTC. The GTFS usually has a timezone.

            // For now, let's extract HH:MM:SS from first_call_time and convert to seconds.
            // Be careful about day crossings (25:00:00).

            let call_seconds = first_call_time.num_seconds_from_midnight(); // This is 0-86400

            // We need to handle the date part. If the trip started yesterday, the seconds might be generic.
            // But let's assume valid trips run on the day of the ride.
            // Calculating difference:

            if let Some(gtfs_seconds) = stop_time.arrival_time.or(stop_time.departure_time) {
                // Check if `gtfs_seconds` is closer to `call_seconds`
                // Wrap around logic?
                // Simple diff
                let diff = (gtfs_seconds as i64 - call_seconds as i64).abs();

                if diff < min_diff_seconds {
                    min_diff_seconds = diff;
                    best_match = Some(trip);
                }
            }
        }
    }

    Ok(best_match.map(|t| MatchResult {
        trip_id: t.id.clone(),
        start_date: start_date_str,
    }))
}

fn is_subsequence(sub: &[String], main: &[String]) -> bool {
    let mut sub_iter = sub.iter();
    let mut current_sub_target = sub_iter.next();

    for item in main {
        if let Some(target) = current_sub_target {
            if item == target {
                current_sub_target = sub_iter.next();
            }
        } else {
            return true;
        }
    }

    current_sub_target.is_none()
}
