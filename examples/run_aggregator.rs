use flixbus_gtfs_realtime::aggregator::Aggregator;
use flixbus_gtfs_realtime::client::FlixbusClient;
use gtfs_structures::Gtfs;
use std::error::Error;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Sync + Send>> {
    // 1. Load GTFS
    let gtfs_path = "gtfs_generic_us.zip";
    if !std::path::Path::new(gtfs_path).exists() {
        println!("Downloading GTFS...");
        let resp = reqwest::get("http://gtfs.gis.flix.tech/gtfs_generic_us.zip").await?;
        let bytes = resp.bytes().await?;
        std::fs::write(gtfs_path, bytes)?;
    }

    println!("Loading GTFS...");
    let gtfs = Gtfs::new(gtfs_path)?;
    println!("GTFS loaded.");

    // 2. Init Aggregator
    let client = FlixbusClient::new();
    let aggregator = Aggregator::new(client, gtfs);

    // 3. Run Global Fetch
    // Limit concurrency to 10 for testing
    println!("Starting global fetch...");
    let response = aggregator.fetch_all_live_data(64).await?;

    println!("Global fetch complete.");
    println!(
        "Vehicle Positions: {} entities",
        response.vehicle_positions.entity.len()
    );
    println!(
        "Trip Updates: {} entities",
        response.trip_updates.entity.len()
    );

    // Optional: Print one entity to verify
    if let Some(e) = response.vehicle_positions.entity.first() {
        println!("First VP: {:?}", e);
    }

    Ok(())
}
