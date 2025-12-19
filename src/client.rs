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
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            "Accept",
            "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8"
                .parse()
                .unwrap(),
        );
        headers.insert(
            "Accept-Language",
            "en-CA,en-US;q=0.7,en;q=0.3".parse().unwrap(),
        );
        headers.insert("Cache-Control", "no-cache".parse().unwrap());
        headers.insert("DNT", "1".parse().unwrap());
        headers.insert("Pragma", "no-cache".parse().unwrap());
        headers.insert("Priority", "u=0, i".parse().unwrap());
        headers.insert("Connection", "keep-alive".parse().unwrap());
        headers.insert("Sec-Fetch-Dest", "document".parse().unwrap());
        headers.insert("Sec-Fetch-Mode", "navigate".parse().unwrap());
        headers.insert("Sec-Fetch-Site", "none".parse().unwrap());
        headers.insert("Sec-Fetch-User", "?1".parse().unwrap());
        headers.insert("Sec-GPC", "1".parse().unwrap());
        headers.insert("Upgrade-Insecure-Requests", "1".parse().unwrap());
        headers.insert(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:146.0) Gecko/20100101 Firefox/146.0"
                .parse()
                .unwrap(),
        );

        let client = Client::builder()
            .default_headers(headers)
            .cookie_store(true)
            .build()
            .expect("Failed to build HTTP client");

        Self { client }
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
