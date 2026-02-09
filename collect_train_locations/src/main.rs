#[macro_use]
extern crate log;
extern crate simplelog;

mod model;

use std::error::Error;
use std::time::Duration;

use chrono::prelude::*;
use chrono::{DurationRound, TimeDelta};
use geo_types::Point;
use job_scheduler::{Job, JobScheduler};
use questdb::ingress::{Sender, TimestampMicros};
use reqwest::blocking::Client;
use reqwest::header;
use serde::Deserialize;

use collect_train_locations::{Wgs84ToRdnew, configure_logger};

use crate::model::{TrainModel, TrainResponse};

const URL_TRAIN_LOCATIONS: &str = "https://gateway.apiportal.ns.nl/virtual-train-api/api/vehicle";
const INTERVAL_SECONDS: i32 = 10;

#[derive(Deserialize)]
struct AppConfig {
    ns_api_key: String,
    qdb_client_conf: String,
}

/// Get current train locations from NS by calling their API
fn get_train_locations(http_client: &Client) -> Result<Vec<TrainModel>, reqwest::Error> {
    // calling and storing is all this crate does, so there is no need for async
    let response = http_client
        .get(URL_TRAIN_LOCATIONS)
        .send()?
        .error_for_status()?;
    let data: TrainResponse = response.json()?;
    Ok(data.payload.treinen)
}

fn convert_coordinates(train_locations: &[TrainModel]) -> Result<Vec<Point>, Box<dyn Error>> {
    let lats: Vec<f64> = train_locations.iter().map(|tl| tl.lat).collect();
    let lons: Vec<f64> = train_locations.iter().map(|tl| tl.lng).collect();
    let xy_points = Wgs84ToRdnew::convert_multiple(&lats, &lons)?;
    Ok(xy_points)
}

/// Store train locations in QuestDB
fn store_train_locations(
    train_locations: &[TrainModel],
    xy_points: &[Point],
    timestamp: DateTime<Utc>,
    qdb_sender: &mut Sender,
) -> Result<(), Box<dyn Error>> {
    let mut buffer = qdb_sender.new_buffer();

    for (tl, p) in train_locations.iter().zip(xy_points.iter()) {
        buffer
            .table("train_locations")?
            .symbol("train_id", &tl.rit_id)?
            .symbol("train_type", &tl.trein_type)?
            .symbol("source", &tl.bron)?
            .column_f64("lat", tl.lat)?
            .column_f64("lng", tl.lng)?
            .column_i64("x", p.x().round() as i64)?
            .column_i64("y", p.y().round() as i64)?
            .column_f64("speed", tl.snelheid)?
            .column_f64("direction", tl.richting)?
            .column_f64("accuracy", tl.horizontale_nauwkeurigheid)?
            .at(TimestampMicros::from_datetime(timestamp))?;
    }

    qdb_sender.flush(&mut buffer)?;
    Ok(())
}

/// Get, map and store train locations
fn collect_train_locations(
    http_client: &Client,
    qdb_sender: &mut Sender,
) -> Result<(), Box<dyn Error>> {
    let start_time = Utc::now();
    let rounded_time = start_time
        .duration_round(TimeDelta::seconds(INTERVAL_SECONDS as i64))
        .unwrap();
    let train_locations = get_train_locations(http_client)?;
    let xy_points = convert_coordinates(&train_locations)?;
    store_train_locations(&train_locations, &xy_points, rounded_time, qdb_sender)?;
    let duration = Utc::now() - start_time;
    info!(
        "Collected {:?} train locations in {:.2} seconds.",
        train_locations.len(),
        duration.as_seconds_f64()
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    dotenv::dotenv().ok();
    let config: AppConfig = envy::from_env()?;
    configure_logger();

    let mut headers = header::HeaderMap::new();
    headers.insert(
        "Ocp-Apim-Subscription-Key",
        header::HeaderValue::from_str(&config.ns_api_key)?,
    );
    let http_client = Client::builder()
        .default_headers(headers)
        .connect_timeout(Duration::from_secs(1)) // establishing connection
        .timeout(Duration::from_secs(5)) // total request time
        .build()?;

    let mut qdb_sender = Sender::from_conf(&config.qdb_client_conf)?;

    info!("Application is ready.");

    let mut sched = JobScheduler::new();
    sched.add(Job::new(
        format!("0/{} * * * * *", INTERVAL_SECONDS).parse()?,
        || {
            if let Err(e) = collect_train_locations(&http_client, &mut qdb_sender) {
                error!("Failed to collect trains: {:?}", e);
            }
        },
    ));

    loop {
        sched.tick();
        std::thread::sleep(Duration::from_millis(500));
    }
}
