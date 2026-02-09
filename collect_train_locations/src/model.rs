use serde::Deserialize;

#[derive(Deserialize, Debug)]
pub struct TrainModel {
    // treinNummer: i32,
    #[serde(rename = "ritId")]
    pub rit_id: String,
    pub lat: f64,
    pub lng: f64,
    pub snelheid: f64,
    pub richting: f64,
    #[serde(rename = "horizontaleNauwkeurigheid")]
    pub horizontale_nauwkeurigheid: f64,
    #[serde(rename = "type")]
    pub trein_type: String,
    pub bron: String,
}

#[derive(Deserialize, Debug)]
pub struct TrainPayload {
    pub treinen: Vec<TrainModel>,
}

#[derive(Deserialize, Debug)]
pub struct TrainResponse {
    pub payload: TrainPayload,
}
