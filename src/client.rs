use crate::models::{TimetableResponse, TripUpdate};
use chrono::{DateTime, Utc};
use reqwest::Client;
use std::error::Error;
use uuid::Uuid;

const BASE_URL_GIS: &str = "https://global.api.flixbus.com/gis/v2";
const BASE_URL_TRACK: &str = "https://global.api.flixbus.com/gis/v3";
const API_KEY: &str = "7781b8fa-07cf-4ab7-8b62-1f3178523ba0"; // Hardcoded from prompt

pub struct FlixbusClient {
    client: Client,
}

impl FlixbusClient {
    pub fn new() -> Self {
        Self {
            client: Client::new(),
        }
    }

    pub async fn fetch_departures(
        &self,
        stop_id: Uuid,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> Result<TimetableResponse, Box<dyn Error>> {
        let url = format!("{}/timetable/{}/departures", BASE_URL_GIS, stop_id);
        let params = [
            ("from", from.to_rfc3339()),
            ("to", to.to_rfc3339()),
            ("apiKey", API_KEY.to_string()),
        ];

        let resp = self.client.get(&url).query(&params).send().await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await?;
            return Err(format!("API Error {}: {}", status, text).into());
        }

        // Debug
        // let text = resp.text().await?;
        // println!("Response: {}", text);
        // let val: TimetableResponse = serde_json::from_str(&text)?;
        // Ok(val)

        let resp = resp.json::<TimetableResponse>().await?;
        Ok(resp)
    }

    pub async fn fetch_arrivals(
        &self,
        stop_id: Uuid,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> Result<TimetableResponse, Box<dyn Error>> {
        let url = format!("{}/timetable/{}/arrivals", BASE_URL_GIS, stop_id);
        let params = [
            ("from", from.to_rfc3339()),
            ("to", to.to_rfc3339()),
            ("apiKey", API_KEY.to_string()),
        ];

        let resp = self.client.get(&url).query(&params).send().await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await?;
            return Err(format!("API Error {}: {}", status, text).into());
        }
        let resp = resp.json::<TimetableResponse>().await?;
        Ok(resp)
    }

    pub async fn fetch_ride(&self, ride_id: Uuid) -> Result<TripUpdate, Box<dyn Error>> {
        let url = format!("{}/ride/{}?apiKey={}", BASE_URL_TRACK, ride_id, API_KEY);
        let resp = self.client.get(&url).send().await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await?;
            return Err(format!("API Error {}: {}", status, text).into());
        }
        let resp = resp.json::<TripUpdate>().await?;
        Ok(resp)
    }
}
