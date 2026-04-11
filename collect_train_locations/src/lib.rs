use std::error::Error;

use geo_types::Point;
use proj::Proj;

const ESPG_WGS84: &str = "EPSG:4326";
const ESPG_RDNEW: &str = "EPSG:28992";

pub struct Wgs84ToRdnew {}

impl Wgs84ToRdnew {
    pub fn convert_multiple(lats: &[f64], lons: &[f64]) -> Result<Vec<Point>, Box<dyn Error>> {
        let mut points: Vec<Point> = lats
            .iter()
            .zip(lons.iter())
            .map(|(lat, lng)| Point::new(*lng, *lat)) // NOTE order lng-lat
            .collect();

        let proj = Proj::new_known_crs(ESPG_WGS84, ESPG_RDNEW, None)?;
        let _ = proj.convert_array(&mut points);
        Ok(points)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_convert_coords() {
        // onze lieve vrouwetoren, amersfoort
        let lat = [52.155172];
        let lng = [5.387201];
        let point = Wgs84ToRdnew::convert_multiple(&lat, &lng).unwrap()[0];
        assert!((point.x() - 155000.0).abs() < 1.0);
        assert!((point.y() - 463000.0).abs() < 1.0);
    }
}
