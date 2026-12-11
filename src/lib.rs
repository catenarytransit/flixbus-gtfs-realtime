pub mod aggregator;
pub mod client;
pub mod feed_builder;
pub mod matcher;
pub mod models; // We'll create this next

#[cfg(test)]
mod schedule_compatibility {
    #[test]
    fn aggregator_accepts_current_gtfs() {
        let gtfs = gtfs_structures::Gtfs::default();
        let _aggregator =
            crate::aggregator::Aggregator::new(crate::client::FlixbusClient::new(), gtfs);
    }
}
