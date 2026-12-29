use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketLocation {
    pub region: String, // "north_america" | "europe" | "apac" | "middle_east" | "latam"
    pub country: String,
    pub state_or_province: String,
    pub city: String,
    pub lat: f64,
    pub lon: f64,
}

impl MarketLocation {
    pub fn display_label(&self) -> String {
        if self.state_or_province.is_empty() || self.state_or_province == self.city {
            format!("{}, {}", self.city, self.country)
        } else {
            format!("{}, {}, {}", self.city, self.state_or_province, self.country)
        }
    }
}

pub const TARGET_INDUSTRIES: &[&str] = &[
    "software",
    "SaaS",
    "AI automation",
    "logistics",
    "fintech",
    "healthtech",
    "ecommerce",
    "manufacturing",
    "data analytics",
    "marketing agency",
    "real estate tech",
    "edtech",
];

/// Curated global catalog of major countries, states/provinces, and commercial hubs.
pub fn global_markets() -> Vec<MarketLocation> {
    let raw: &[(&str, &str, &str, &str, f64, f64)] = &[
        // North America
        ("north_america", "US", "California", "San Francisco", 37.7749, -122.4194),
        ("north_america", "US", "California", "Los Angeles", 34.0522, -118.2437),
        ("north_america", "US", "New York", "New York City", 40.7128, -74.0060),
        ("north_america", "US", "Texas", "Austin", 30.2672, -97.7431),
        ("north_america", "US", "Texas", "Dallas", 32.7767, -96.7970),
        ("north_america", "US", "Illinois", "Chicago", 41.8781, -87.6298),
        ("north_america", "US", "Washington", "Seattle", 47.6062, -122.3321),
        ("north_america", "US", "Massachusetts", "Boston", 42.3601, -71.0589),
        ("north_america", "US", "Florida", "Miami", 25.7617, -80.1918),
        ("north_america", "US", "Colorado", "Denver", 39.7392, -104.9903),
        ("north_america", "US", "Georgia", "Atlanta", 33.7490, -84.3880),
        ("north_america", "CA", "Ontario", "Toronto", 43.6532, -79.3832),
        ("north_america", "CA", "British Columbia", "Vancouver", 49.2827, -123.1207),
        ("north_america", "CA", "Quebec", "Montreal", 45.5017, -73.5673),
        ("north_america", "CA", "Alberta", "Calgary", 51.0447, -114.0719),
        // Europe
        ("europe", "UK", "England", "London", 51.5072, -0.1276),
        ("europe", "UK", "England", "Manchester", 53.4808, -2.2426),
        ("europe", "UK", "Scotland", "Edinburgh", 55.9533, -3.1883),
        ("europe", "UK", "England", "Bristol", 51.4545, -2.5879),
        ("europe", "DE", "Berlin", "Berlin", 52.5200, 13.4050),
        ("europe", "DE", "Bavaria", "Munich", 48.1351, 11.5820),
        ("europe", "DE", "Hamburg", "Hamburg", 53.5511, 9.9937),
        ("europe", "DE", "Hesse", "Frankfurt", 50.1109, 8.6821),
        ("europe", "FR", "Île-de-France", "Paris", 48.8566, 2.3522),
        ("europe", "FR", "Auvergne-Rhône-Alpes", "Lyon", 45.7640, 4.8357),
        ("europe", "NL", "North Holland", "Amsterdam", 52.3676, 4.9041),
        ("europe", "NL", "South Holland", "Rotterdam", 51.9244, 4.4777),
        ("europe", "IE", "Leinster", "Dublin", 53.3498, -6.2603),
        ("europe", "SE", "Stockholm", "Stockholm", 59.3293, 18.0686),
        ("europe", "DK", "Capital Region", "Copenhagen", 55.6761, 12.5683),
        ("europe", "NO", "Oslo", "Oslo", 59.9139, 10.7522),
        ("europe", "FI", "Uusimaa", "Helsinki", 60.1699, 24.9384),
        ("europe", "CH", "Zurich", "Zurich", 47.3769, 8.5417),
        ("europe", "CH", "Geneva", "Geneva", 46.2044, 6.1432),
        ("europe", "ES", "Madrid", "Madrid", 40.4168, -3.7038),
        ("europe", "ES", "Catalonia", "Barcelona", 41.3874, 2.1686),
        ("europe", "IT", "Lombardy", "Milan", 45.4642, 9.1900),
        ("europe", "IT", "Lazio", "Rome", 41.9028, 12.4964),
        ("europe", "PL", "Masovia", "Warsaw", 52.2297, 21.0122),
        ("europe", "PT", "Lisbon", "Lisbon", 38.7223, -9.1393),
        ("europe", "BE", "Brussels", "Brussels", 50.8503, 4.3517),
        ("europe", "AT", "Vienna", "Vienna", 48.2082, 16.3738),
        // Asia-Pacific
        ("apac", "AU", "New South Wales", "Sydney", -33.8688, 151.2093),
        ("apac", "AU", "Victoria", "Melbourne", -37.8136, 144.9631),
        ("apac", "AU", "Queensland", "Brisbane", -27.4705, 153.0260),
        ("apac", "AU", "Western Australia", "Perth", -31.9523, 115.8613),
        ("apac", "NZ", "Auckland", "Auckland", -36.8485, 174.7633),
        ("apac", "SG", "Singapore", "Singapore", 1.3521, 103.8198),
        ("apac", "JP", "Tokyo", "Tokyo", 35.6762, 139.6503),
        ("apac", "JP", "Osaka", "Osaka", 34.6937, 135.5023),
        ("apac", "KR", "Seoul", "Seoul", 37.5665, 126.9780),
        ("apac", "IN", "Karnataka", "Bengaluru", 12.9716, 77.5946),
        ("apac", "IN", "Maharashtra", "Mumbai", 19.0760, 72.8777),
        ("apac", "IN", "Telangana", "Hyderabad", 17.3850, 78.4867),
        ("apac", "IN", "Delhi", "New Delhi", 28.6139, 77.2090),
        ("apac", "MY", "Kuala Lumpur", "Kuala Lumpur", 3.1390, 101.6869),
        ("apac", "ID", "Jakarta", "Jakarta", -6.2088, 106.8456),
        ("apac", "TH", "Bangkok", "Bangkok", 13.7563, 100.5018),
        ("apac", "BD", "Dhaka", "Dhaka", 23.8103, 90.4125),
        // Middle East
        ("middle_east", "AE", "Dubai", "Dubai", 25.2048, 55.2708),
        ("middle_east", "AE", "Abu Dhabi", "Abu Dhabi", 24.4539, 54.3773),
        ("middle_east", "SA", "Riyadh", "Riyadh", 24.7136, 46.6753),
        ("middle_east", "QA", "Doha", "Doha", 25.2854, 51.5310),
        // Latin America
        ("latam", "BR", "São Paulo", "São Paulo", -23.5505, -46.6333),
        ("latam", "BR", "Rio de Janeiro", "Rio de Janeiro", -22.9068, -43.1729),
        ("latam", "MX", "CDMX", "Mexico City", 19.4326, -99.1332),
        ("latam", "MX", "Nuevo León", "Monterrey", 25.6866, -100.3161),
        ("latam", "AR", "Buenos Aires", "Buenos Aires", -34.6037, -58.3816),
        ("latam", "CO", "Bogotá", "Bogotá", 4.7110, -74.0721),
        ("latam", "CL", "Santiago", "Santiago", -33.4489, -70.6693),
    ];

    raw.iter()
        .map(|(region, country, state, city, lat, lon)| MarketLocation {
            region: (*region).to_string(),
            country: (*country).to_string(),
            state_or_province: (*state).to_string(),
            city: (*city).to_string(),
            lat: *lat,
            lon: *lon,
        })
        .collect()
}

/// Filters global markets by optional region codes (`all` returns every hub).
pub fn filter_markets(enabled_regions: &[String]) -> Vec<MarketLocation> {
    let all = global_markets();
    if enabled_regions.is_empty() || enabled_regions.iter().any(|r| r == "all") {
        return all;
    }
    let filtered: Vec<_> = all
        .into_iter()
        .filter(|m| enabled_regions.iter().any(|r| r.eq_ignore_ascii_case(&m.region)))
        .collect();
    if filtered.is_empty() {
        global_markets()
    } else {
        filtered
    }
}

/// Picks the next rotating `(MarketLocation, industry)` pair for a given cycle cursor.
pub fn next_market_and_industry(cursor: u64, enabled_regions: &[String]) -> (MarketLocation, String) {
    let markets = filter_markets(enabled_regions);
    let m_idx = (cursor as usize) % markets.len();
    let i_idx = ((cursor as usize) / markets.len()) % TARGET_INDUSTRIES.len();
    (markets[m_idx].clone(), TARGET_INDUSTRIES[i_idx].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_across_all_global_regions() {
        let all = global_markets();
        assert!(all.len() >= 60);
        let regions: std::collections::HashSet<_> = all.iter().map(|m| m.region.as_str()).collect();
        assert!(regions.contains("north_america"));
        assert!(regions.contains("europe"));
        assert!(regions.contains("apac"));
        assert!(regions.contains("middle_east"));
        assert!(regions.contains("latam"));

        let (m0, i0) = next_market_and_industry(0, &[]);
        let (m20, _) = next_market_and_industry(20, &[]);
        assert_ne!(m0.country, m20.country);
        assert!(!i0.is_empty());
    }
}
