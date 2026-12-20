mod lines;
mod other;
mod stops;

use serde_json::{Map, Value};
use std::borrow::Cow;

type Args = Map<String, Value>;

pub struct Request {
    pub path: Vec<String>,
    pub query: Vec<(String, String)>,
}

pub fn route(name: &str, a: &Args) -> Request {
    let s = |key| a.get(key).and_then(Value::as_str).unwrap_or_default();
    let has = |key| !s(key).is_empty();
    let id = s("id");
    let ids = s("ids");
    let modes = s("modes");

    macro_rules! get {
        ([$($segment:expr),+ $(,)?] $(; $($key:literal $(=> $alias:literal)?),* $(,)?)?) => {{
            #[allow(unused_mut)]
            let mut query = Vec::new();
            $($(param(&mut query, a, $key, get!(@key $key $(, $alias)?));)*)?
            Request { path: vec![$($segment.to_string()),+], query }
        }};
        (@key $key:literal, $alias:literal) => { $alias };
        (@key $key:literal) => { $key };
    }

    match name {
        "accident_stats" => get!(["AccidentStats", show(&a["year"])]),
        "air_quality" => get!(["AirQuality"]),
        "bike_point_search" if has("query") => get!(["BikePoint", "Search"]; "query"),
        "bike_point_search" => get!(["BikePoint"]),
        "bike_point_by_id" => get!(["BikePoint", id]),
        "cabwise_search" => get!(["Cabwise", "search"]; "lat", "lon", "radius", "optype", "name",
            "maxResults", "twentyFourSevenOnly", "wc"),
        "journey_plan" => get!(["Journey", "JourneyResults", s("from"), "to", s("to")];
            "via", "date", "time", "timeIs", "journeyPreference", "mode", "accessibilityPreference",
            "maxWalkingMinutes", "walkingSpeed", "cyclePreference", "alternativeCycle",
            "alternativeWalking", "nationalSearch"),
        "line_search" => get!(["Line", "Search", s("query")]; "modes", "serviceTypes"),
        "line_lookup" if has("modes") => get!(["Line", "Mode", modes]),
        "line_lookup" => get!(["Line", ids]),
        "line_status" if a.contains_key("severity") => {
            get!(["Line", "Status", show(&a["severity"])])
        }
        "line_status" if dated(a) => {
            get!(["Line", ids, "Status", iso(s("startDate")), "to", iso(s("endDate"))]; "detail")
        }
        "line_status" if has("modes") => get!(["Line", "Mode", modes, "Status"]; "detail"),
        "line_status" => get!(["Line", ids, "Status"]; "detail"),
        "line_disruptions" if has("modes") => get!(["Line", "Mode", modes, "Disruption"]),
        "line_disruptions" => get!(["Line", ids, "Disruption"]),
        "line_routes" if has("modes") => get!(["Line", "Mode", modes, "Route"]; "serviceTypes"),
        "line_routes" if has("ids") => get!(["Line", ids, "Route"]; "serviceTypes"),
        "line_routes" => get!(["Line", "Route"]; "serviceTypes"),
        "line_route_sequence" => {
            get!(["Line", id, "Route", "Sequence", s("direction")]; "serviceTypes", "excludeCrowding")
        }
        "line_stop_points" => {
            get!(["Line", id, "StopPoints"]; "tflOperatedNationalRailStationsOnly")
        }
        "line_arrivals" => {
            get!(["Line", ids, "Arrivals", s("stopPointId")]; "direction", "destinationStationId")
        }
        "line_timetable" if has("toStopPointId") => get!([
            "Line",
            id,
            "Timetable",
            s("fromStopPointId"),
            "to",
            s("toStopPointId")
        ]),
        "line_timetable" => get!(["Line", id, "Timetable", s("fromStopPointId")]),
        "mode_arrivals" => get!(["Mode", s("mode"), "Arrivals"]; "count"),
        "occupancy_car_parks" if has("id") => get!(["Occupancy", "CarPark", id]),
        "occupancy_car_parks" => get!(["Occupancy", "CarPark"]),
        "occupancy_bike_points" => get!(["Occupancy", "BikePoints", ids]),
        "occupancy_charge_connectors" if has("ids") => get!(["Occupancy", "ChargeConnector", ids]),
        "occupancy_charge_connectors" => get!(["Occupancy", "ChargeConnector"]),
        "place_search" => get!(["Place", "Search"]; "name", "types"),
        "place_by_id" => get!(["Place", id]; "includeChildren"),
        "place_by_geo" => get!(["Place"]; "lat", "lon", "radius", "types" => "type", "maxResults"),
        "place_by_type" => get!(["Place", "Type", s("types")]),
        "road_lookup" if has("ids") => get!(["Road", ids]),
        "road_lookup" => get!(["Road"]),
        "road_disruptions" => get!(["Road", if has("ids") { ids } else { "all" }, "Disruption"];
            "stripContent", "severities", "categories", "closures"),
        "search" if s("scope") == "bus_schedules" => get!(["Search", "BusSchedules"]; "query"),
        "search" => get!(["Search"]; "query"),
        "stoppoint_search" => {
            get!(["StopPoint", "Search"]; "query", "modes", "maxResults", "lines",
            "faresOnly", "includeHubs", "tflOperatedNationalRailStationsOnly")
        }
        "stoppoint_by_ids" => get!(["StopPoint", ids]; "includeCrowdingData"),
        "stoppoint_lookup" if has("types") && a.contains_key("page") => {
            get!(["StopPoint", "Type", s("types"), "page", show(&a["page"])])
        }
        "stoppoint_lookup" if has("types") => get!(["StopPoint", "Type", s("types")]),
        "stoppoint_lookup" => {
            let mut request = get!(["StopPoint", "Mode", modes]; "page");
            if request.query.is_empty() {
                request.query.push(("page".into(), "1".into()));
            }
            request
        }
        "stoppoint_by_sms" => get!(["StopPoint", "Sms", id]; "output"),
        "stoppoint_by_geo" => get!(["StopPoint"]; "lat", "lon", "stopTypes", "radius", "modes",
            "useStopPointHierarchy", "categories", "returnLines"),
        "stoppoint_service_types" => get!(["StopPoint", "ServiceTypes"]; "id", "lineIds", "modes"),
        "stoppoint_arrivals" if flag(a, "includeDepartures") => {
            get!(["StopPoint", id, "ArrivalDepartures"]; "lineIds")
        }
        "stoppoint_arrivals" => get!(["StopPoint", id, "Arrivals"]),
        "stoppoint_disruptions" if has("modes") => {
            get!(["StopPoint", "Mode", modes, "Disruption"]; "includeRouteBlockedStops")
        }
        "stoppoint_disruptions" => {
            get!(["StopPoint", ids, "Disruption"]; "getFamily", "includeRouteBlockedStops", "flattenResponse")
        }
        "stoppoint_reachable_from" => {
            get!(["StopPoint", id, "CanReachOnLine", s("lineId")]; "serviceTypes")
        }
        "stoppoint_direction" => {
            get!(["StopPoint", id, "DirectionTo", s("toStopPointId")]; "lineId")
        }
        "stoppoint_route" => get!(["StopPoint", id, "Route"]; "serviceTypes"),
        "stoppoint_crowding" => get!(["StopPoint", id, "Crowding", s("line")]; "direction"),
        "stoppoint_places" if matches!(s("type"), "CarParks" | "TaxiRanks") => {
            get!(["StopPoint", id, s("type")])
        }
        "stoppoint_places" => get!(["StopPoint", id, "placeTypes"]; "placeTypes"),
        "vehicle_emission_surcharge" => get!(["Vehicle", "EmissionSurcharge"]; "vrm"),
        "vehicle_ulez_compliance" => get!(["Vehicle", "UlezCompliance"]; "vrm"),
        "vehicle_arrivals" => get!(["Vehicle", s("vehicleIds"), "Arrivals"]),
        _ => unreachable!("tool must be in catalog"),
    }
}

pub fn render(name: &str, arguments: &Args, data: &Value) -> String {
    match name {
        "journey_plan" => journey(arguments, data),
        name if name.starts_with("line_") || name == "mode_arrivals" => {
            lines::render(name, arguments, data)
        }
        name if name.starts_with("stoppoint_") => stops::render(name, arguments, data),
        _ => other::render(name, arguments, data),
    }
}

fn param(query: &mut Vec<(String, String)>, a: &Args, key: &str, alias: &str) {
    if let Some(value) = a.get(key).filter(|v| v.as_str() != Some("")) {
        query.push((alias.into(), show(value).into_owned()));
    }
}

fn flag(a: &Args, key: &str) -> bool {
    a.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn dated(a: &Args) -> bool {
    ["ids", "startDate", "endDate"].iter().all(|key| {
        a.get(*key)
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty())
    })
}

fn iso(date: &str) -> String {
    if date.len() == 8 && date.is_ascii() {
        format!("{}-{}-{}", &date[..4], &date[4..6], &date[6..])
    } else {
        date.into()
    }
}

fn show(v: &Value) -> Cow<'_, str> {
    match v {
        Value::String(s) => Cow::Borrowed(s),
        Value::Number(n) if n.is_f64() => Cow::Owned(n.as_f64().unwrap().to_string()),
        _ => Cow::Owned(v.to_string()),
    }
}

fn field<'a>(object: &'a Value, keys: &[&str], fallback: &'a str) -> Cow<'a, str> {
    keys.iter()
        .map(|k| &object[k])
        .find(|v| !v.is_null())
        .map_or(Cow::Borrowed(fallback), show)
}

fn value(a: &Args, key: &str) -> String {
    a.get(key)
        .map_or_else(|| "undefined".into(), |v| show(v).into_owned())
}

fn arg<'a>(a: &'a Args, key: &str) -> &'a str {
    a.get(key).and_then(Value::as_str).unwrap_or("")
}

fn nonempty(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty())
}

fn array(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn joined(items: &[Value], separator: &str, format: impl Fn(&Value) -> String) -> String {
    items.iter().map(format).collect::<Vec<_>>().join(separator)
}

fn arrival_time(v: &Value) -> String {
    if let Some(seconds) = v["timeToStation"].as_f64() {
        format!("{} min", (seconds / 60.0 + 0.5).floor() as i64)
    } else {
        field(v, &["expectedArrival"], "?").into_owned()
    }
}

fn arrivals(data: &[Value]) -> Vec<&Value> {
    let seconds = |v: &Value| v["timeToStation"].as_f64().unwrap_or(0.0);
    let mut sorted: Vec<_> = data.iter().collect();
    sorted.sort_by(|l, r| seconds(l).total_cmp(&seconds(r)));
    sorted
}

fn format_arrival(v: &Value) -> String {
    let prefix = ["stationName", "lineName"]
        .iter()
        .filter_map(|k| nonempty(&v[k]))
        .collect::<Vec<_>>()
        .join(" — ");
    let prefix = if prefix.is_empty() {
        prefix
    } else {
        format!("{prefix} → ")
    };
    let platform = nonempty(&v["platformName"]).map_or_else(String::new, |p| format!(" via {p}"));
    format!(
        "  {prefix}{}{}{platform} — {}",
        if prefix.is_empty() { "→ " } else { "" },
        field(v, &["destinationName"], "?"),
        arrival_time(v)
    )
}

fn journey(a: &Args, data: &Value) -> String {
    let trips = array(&data["journeys"]);
    if trips.is_empty() {
        return "No journeys found for the given parameters.".into();
    }
    let sections = trips
        .iter()
        .enumerate()
        .map(|(i, j)| {
            let mut lines = vec![format!(
                "Journey {}:\n  Total Duration: {} minutes\n  Departs: {}\n  Arrives: {}",
                i + 1,
                field(j, &["duration"], "??"),
                field(j, &["startDateTime"], "??"),
                field(j, &["arrivalDateTime"], "??")
            )];
            let legs = array(&j["legs"]);
            if !legs.is_empty() {
                lines.push("  Legs:".into());
                for leg in legs {
                    lines.push(format!(
                        "    • {} — {} → {} ({} min)",
                        field(&leg["mode"], &["name"], "??").to_uppercase(),
                        field(&leg["departurePoint"], &["commonName"], "?"),
                        field(&leg["arrivalPoint"], &["commonName"], "?"),
                        field(leg, &["duration"], "??")
                    ));
                    if let Some(summary) = nonempty(&leg["instruction"]["summary"]) {
                        lines.push(format!("      {summary}"));
                    }
                }
            }
            lines.join("\n")
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    format!(
        "Journey options from \"{}\" to \"{}\":\n\n{sections}",
        arg(a, "from"),
        arg(a, "to")
    )
}

pub fn disambiguation(result: &Value) -> String {
    let mut lines = vec![
        "The location you entered is ambiguous. Please retry journey_plan using one of the exact `parameterValue` IDs below.".to_string(),
        String::new(),
    ];
    for (side, key) in [
        ("From", "fromLocationDisambiguation"),
        ("To", "toLocationDisambiguation"),
    ] {
        let d = &result[key];
        let options = array(&d["disambiguationOptions"]);
        if matches!(d["matchStatus"].as_str(), Some("identified" | "empty")) || options.is_empty() {
            continue;
        }
        lines.push(format!(
            "{side} — possible matches (use parameterValue as the `from`/`to` argument):"
        ));
        for item in options.iter().take(5) {
            let place = &item["place"];
            let kind =
                nonempty(&place["placeType"]).map_or_else(String::new, |kind| format!(" ({kind})"));
            lines.push(format!(
                "  • \"{}\"  →  {}{kind}",
                field(item, &["parameterValue"], "undefined"),
                field(place, &["commonName"], "?")
            ));
        }
        lines.push(String::new());
    }
    lines.push("Tip: For tube stations, ICS codes (e.g. \"1000129\" for King's Cross) are the most reliable identifiers.".into());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn formats_whole_and_fractional_numeric_query_params() {
        let args = json!({"lat": 51.5033, "lon": -0.1148, "radius": 100.5, "maxResults": 2.0});
        let request = route("cabwise_search", args.as_object().unwrap());
        assert_eq!(
            request
                .query
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str()))
                .collect::<Vec<_>>(),
            [
                ("lat", "51.5033"),
                ("lon", "-0.1148"),
                ("radius", "100.5"),
                ("maxResults", "2")
            ]
        );
    }

    #[test]
    fn sorts_and_formats_arrivals_with_rounded_minutes_and_platform() {
        let incoming = [
            json!({"destinationName": "Brixton", "timeToStation": 180}),
            json!({
                "stationName": "Victoria",
                "lineName": "Victoria",
                "destinationName": "Walthamstow Central",
                "platformName": "Northbound",
                "timeToStation": 90
            }),
        ];
        let sorted = arrivals(&incoming);
        assert_eq!(
            format_arrival(sorted[0]),
            "  Victoria — Victoria → Walthamstow Central via Northbound — 2 min"
        );
        assert_eq!(format_arrival(sorted[1]), "  → Brixton — 3 min");
    }

    #[test]
    fn preserves_the_full_stop_id_list_in_one_path_segment() {
        let args = json!({"ids": "940GZZLUWLO,940GZZLUVIC"});
        let request = route("stoppoint_by_ids", args.as_object().unwrap());
        assert_eq!(request.path, ["StopPoint", "940GZZLUWLO,940GZZLUVIC"]);
        assert!(request.query.is_empty());
    }
}
