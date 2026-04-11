use chrono::prelude::*;
use chrono::{DurationRound, TimeDelta};
use job_scheduler::{Job, JobScheduler};
use log::{debug, info};
use questdb::ingress::{Sender, TimestampMicros};
use reqwest::blocking::Client;
use shared::{AppConfig, configure_logger, create_ns_api_client};
use std::error::Error;
use std::time::Duration;

const URL_TRAIN_INFO: &str = "https://gateway.apiportal.ns.nl/virtual-train-api/api/v1/trein";
const INTERVAL_MINUTES: i32 = 60;

struct TrainInfo {
    train_id: String,        // is actually the journey id ('rit id')
    first_part_type: String, // the material type of the first part ('treindeel') of the train, e.g. 'VIRM IV'
}

fn get_train_info(http_client: &Client) -> Result<Vec<TrainInfo>, Box<dyn Error>> {
    // calling and storing is all this crate does, so there is no need for async
    let response = http_client.get(URL_TRAIN_INFO).send()?.error_for_status()?;
    let result: serde_json::Value = response.json()?;
    let mut train_infos: Vec<TrainInfo> = Vec::new();
    for (train_id, stations) in result.as_object().unwrap() {
        for (_station_id, station_data) in stations.as_object().unwrap() {
            let first_part_type = station_data["treindelen"].as_array().unwrap()[0]["type"]
                .as_str()
                .unwrap();
            let train_info = TrainInfo {
                train_id: train_id.clone(),
                first_part_type: first_part_type.to_string(),
            };
            train_infos.push(train_info);
            break; // do not loop through all stations, only take first
        }
    }
    Ok(train_infos)
}

fn store_train_info(
    train_infos: &[TrainInfo],
    timestamp: DateTime<Utc>,
    qdb_sender: &mut Sender,
) -> Result<(), Box<dyn Error>> {
    let mut buffer = qdb_sender.new_buffer();

    for ti in train_infos.iter() {
        buffer
            .table("train_info")?
            .symbol("train_id", &ti.train_id)?
            .symbol("first_part_type", &ti.first_part_type)?
            .at(TimestampMicros::from_datetime(timestamp))?;
    }

    qdb_sender.flush(&mut buffer)?;
    Ok(())
}

fn collect_train_info(http_client: &Client, qdb_sender: &mut Sender) -> Result<(), Box<dyn Error>> {
    let start_time = Utc::now();
    let rounded_time = start_time
        .duration_round(TimeDelta::minutes(INTERVAL_MINUTES as i64))
        .unwrap();

    let train_info = get_train_info(http_client)?;
    for info in &train_info {
        debug!(
            "Train ID: {}, First Part Type: {}",
            info.train_id, info.first_part_type
        );
    }

    store_train_info(&train_info, rounded_time, qdb_sender)?;

    let duration = Utc::now() - start_time;
    info!(
        "Collected {} train infos in {:.2} seconds.",
        train_info.len(),
        duration.as_seconds_f64()
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    dotenv::dotenv().ok();
    let config: AppConfig = envy::from_env()?;
    configure_logger();

    let http_client = create_ns_api_client(&config.ns_api_key)?;
    let mut qdb_sender = Sender::from_conf(&config.qdb_client_conf)?;
    info!("Application is ready.");

    if !config.enable_schedule {
        info!("Schedule is disabled. Collecting train info once and exiting.");
        collect_train_info(&http_client, &mut qdb_sender)?;
        return Ok(());
    }

    info!("Schedule is enabled. Collecting train info every full hour.");
    let mut sched = JobScheduler::new();
    sched.add(Job::new("0 0 * * * *".parse()?, || {
        if let Err(e) = collect_train_info(&http_client, &mut qdb_sender) {
            eprintln!("Error collecting train info: {}", e);
        }
    }));

    loop {
        sched.tick();
        std::thread::sleep(Duration::from_millis(500));
    }
}
