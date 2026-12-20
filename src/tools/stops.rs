use super::*;

pub(super) fn render(name: &str, a: &Args, data: &Value) -> String {
    let rows = array(data);
    let len = rows.len();
    let id = arg(a, "id");
    let ids = value(a, "ids");
    let modes = arg(a, "modes");
    let types = arg(a, "types");
    let line_id = arg(a, "lineId");
    match name {
        "stoppoint_search" => {
            let query = arg(a, "query");
            let matches = array(&data["matches"]);
            if matches.is_empty() {
                return format!("No stop points found matching \"{query}\".");
            }
            format!(
                "Stop points matching \"{query}\" ({} of {}):\n\n{}",
                matches.len(),
                field(data, &["total"], "?"),
                joined(matches, "\n", matched_stop)
            )
        }
        "stoppoint_by_ids" => {
            let stops = data
                .as_array()
                .map_or_else(|| stop(data), |rows| joined(rows, "\n", stop));
            format!("Stop point details:\n\n{stops}")
        }
        "stoppoint_lookup" if !types.is_empty() => format!(
            "Stop points of type \"{types}\" ({len}):\n\n{}",
            joined(rows, "\n", stop)
        ),
        "stoppoint_lookup" => {
            let stops = array(&data["stopPoints"]);
            let page = a.get("page").map_or(Cow::Borrowed("1"), show);
            let modes = value(a, "modes");
            format!(
                "Stop points for mode(s) \"{modes}\" (page {page}, {} results):\n\n{}",
                stops.len(),
                joined(stops, "\n", stop)
            )
        }
        "stoppoint_by_sms" => stop(data),
        "stoppoint_by_geo" => {
            let lat = value(a, "lat");
            let lon = value(a, "lon");
            let radius = a.get("radius").map_or(Cow::Borrowed("200"), show);
            let stops = array(&data["stopPoints"]);
            if stops.is_empty() {
                return format!("No stop points found near ({lat}, {lon}) within {radius}m.");
            }
            format!(
                "Stop points near ({lat}, {lon}) within {radius}m ({}):\n\n{}",
                stops.len(),
                joined(stops, "\n", stop)
            )
        }
        "stoppoint_service_types" => {
            if rows.is_empty() {
                return format!("No service types found for stop {id}.");
            }
            format!(
                "Service types at stop {id}:\n\n{}",
                joined(rows, "\n", |s| format!(
                    "{} — {}",
                    field(s, &["lineName", "lineId"], "?"),
                    field(&s["serviceType"], &["name"], "?")
                ))
            )
        }
        "stoppoint_arrivals" => stop_arrivals(a, rows, id),
        "stoppoint_disruptions" if !modes.is_empty() => {
            if rows.is_empty() {
                return format!("No disrupted stops for mode(s): {modes}");
            }
            format!(
                "Disrupted stops for {modes} ({len}):\n\n{}",
                joined(rows, "\n", stop)
            )
        }
        "stoppoint_disruptions" => {
            if rows.is_empty() {
                return format!("No disruptions at stop(s) {ids}.");
            }
            format!(
                "Disruptions at {ids} ({len}):\n\n{}",
                joined(rows, "\n---\n", stop_disruption)
            )
        }
        "stoppoint_reachable_from" => format!(
            "Stops reachable from {id} on {line_id} ({len}):\n\n{}",
            joined(rows, "\n", stop)
        ),
        "stoppoint_direction" => format!(
            "Direction from {id} to {}: {}",
            arg(a, "toStopPointId"),
            show(data)
        ),
        "stoppoint_route" => {
            if rows.is_empty() {
                return format!("No route sections found for stop {id}.");
            }
            format!(
                "Routes serving stop {id} ({len}):\n\n{}",
                joined(rows, "\n", |r| format!(
                    "{} ({}) {}: {} → {}",
                    field(r, &["lineName", "lineId"], "?"),
                    field(r, &["serviceType"], "Regular"),
                    field(r, &["direction"], "?"),
                    field(r, &["originationName"], "?"),
                    field(r, &["destinationName"], "?")
                ))
            )
        }
        "stoppoint_crowding" => {
            let line = arg(a, "line");
            let direction = arg(a, "direction");
            if rows.is_empty() {
                return format!("No crowding data available for stop {id} on {line}.");
            }
            format!(
                "Crowding data for {id} on {line} ({direction}):\n\n{}",
                joined(rows, "\n", |s| {
                    let name = field(s, &["commonName", "naptanId"], "?");
                    let volume = |flow: &Value| flow["value"].as_f64().unwrap_or(0.0);
                    let peak = array(&s["passengerFlows"])
                        .iter()
                        .reduce(|peak, candidate| {
                            if volume(candidate) > volume(peak) {
                                candidate
                            } else {
                                peak
                            }
                        });
                    peak.map_or_else(
                        || format!("{name}: no flow data"),
                        |peak| {
                            format!(
                                "{name}: peak at {} ({} passengers)",
                                field(peak, &["timeSlice"], "?"),
                                field(peak, &["value"], "?")
                            )
                        },
                    )
                })
            )
        }
        "stoppoint_places" => places(a, rows, id),
        _ => unreachable!("not a StopPoint tool"),
    }
}

fn matched_stop(s: &Value) -> String {
    let id = field(s, &["id"], "unavailable");
    let (kind, hint) = if id.starts_with("HUB") {
        (
            "hub",
            " — for arrivals, search for a specific station or stop",
        )
    } else {
        ("stop", "")
    };
    let modes = if s["modes"].is_array() {
        joined(array(&s["modes"]), ", ", |mode| show(mode).into_owned())
    } else {
        "unknown".into()
    };
    format!(
        "{} — {kind} ID: {id} — ICS code: {} — modes: {modes}{hint}",
        field(s, &["name", "id"], "Unknown"),
        field(s, &["icsId"], "unavailable")
    )
}

fn stop(s: &Value) -> String {
    let modes = if s["modes"].is_array() {
        joined(array(&s["modes"]), ", ", |mode| show(mode).into_owned())
    } else {
        "?".into()
    };
    let lines = joined(array(&s["lines"]), ", ", |l| {
        field(l, &["name", "id"], "").into_owned()
    });
    let lines = if lines.is_empty() {
        lines
    } else {
        format!(" — lines: {lines}")
    };
    format!(
        "{} — ID: {} — {} — modes: {modes}{lines}",
        field(s, &["commonName", "name"], "??"),
        field(s, &["icsCode", "naptanId", "id"], "?"),
        field(s, &["stopType"], "?")
    )
}

fn stop_arrivals(a: &Args, rows: &[Value], id: &str) -> String {
    if flag(a, "includeDepartures") {
        if rows.is_empty() {
            return format!("No arrivals/departures at stop {id}.");
        }
        let entries = joined(rows, "\n", |d| {
            let platform =
                nonempty(&d["platformName"]).map_or_else(String::new, |p| format!(" ({p})"));
            format!(
                "  {} → {}{platform} — arr: {} dep: {}",
                field(d, &["lineName"], "?"),
                field(d, &["destinationName"], "?"),
                field(
                    d,
                    &["estimatedTimeOfArrival", "scheduledTimeOfArrival"],
                    "?"
                ),
                field(
                    d,
                    &["estimatedTimeOfDeparture", "scheduledTimeOfDeparture"],
                    "?"
                )
            )
        });
        return format!(
            "Arrival/Departures at {}:\n{entries}",
            field(&rows[0], &["stationName"], id)
        );
    }
    if rows.is_empty() {
        return format!("No arrivals currently predicted at stop {id}.");
    }
    let sorted = arrivals(rows);
    let limit = a
        .get("numberOfArrivals")
        .and_then(Value::as_f64)
        .map_or(rows.len(), |n| {
            if n > 0.0 {
                n as usize
            } else if n < 0.0 {
                rows.len().saturating_sub((-n) as usize)
            } else {
                rows.len()
            }
        });
    let entries = sorted
        .into_iter()
        .take(limit)
        .map(format_arrival)
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "Arrivals at {}:\n{entries}",
        field(&rows[0], &["stationName"], id)
    )
}

fn stop_disruption(d: &Value) -> String {
    let mut parts = vec![
        format!(
            "Category: {}",
            field(d, &["categoryDescription", "category"], "?")
        ),
        format!("Type: {}", field(d, &["type"], "?")),
    ];
    if let Some(info) = nonempty(&d["description"]).or_else(|| nonempty(&d["summary"])) {
        parts.push(format!("Info: {info}"));
    }
    let stops = array(&d["affectedStops"]);
    if !stops.is_empty() {
        parts.push(format!(
            "Affected stops: {}",
            joined(stops, ", ", |s| field(s, &["commonName"], "?").into_owned())
        ));
    }
    parts.join("\n")
}

fn places(a: &Args, rows: &[Value], id: &str) -> String {
    let len = rows.len();
    match arg(a, "type") {
        "CarParks" => {
            if rows.is_empty() {
                return format!("No car parks found near stop {id}.");
            }
            format!(
                "Car parks near stop {id} ({len}):\n\n{}",
                joined(rows, "\n", |cp| {
                    let cp_id = field(cp, &["carParkId", "id"], "?");
                    let name = field(cp, &["name"], &cp_id);
                    let spaces = if cp["facilities"].is_array() {
                        joined(array(&cp["facilities"]), ", ", |f| {
                            format!(
                                "{}: {}",
                                field(f, &["name"], "?"),
                                field(f, &["description"], "?")
                            )
                        })
                    } else {
                        "details unavailable".into()
                    };
                    format!("{name} ({cp_id}) — {spaces}")
                })
            )
        }
        "TaxiRanks" => {
            if rows.is_empty() {
                return format!("No taxi ranks found near stop {id}.");
            }
            format!(
                "Taxi ranks near stop {id} ({len}):\n\n{}",
                joined(rows, "\n", |p| place(p, "TaxiRank"))
            )
        }
        _ => {
            let types = arg(a, "placeTypes");
            let types = if types.is_empty() {
                String::new()
            } else {
                format!(" of type \"{types}\"")
            };
            if rows.is_empty() {
                return format!("No places{types} found at stop {id}.");
            }
            format!(
                "Places{types} at stop {id} ({len}):\n\n{}",
                joined(rows, "\n", |p| place(p, "?"))
            )
        }
    }
}

fn place(p: &Value, fallback: &str) -> String {
    let coords = if p["lat"].is_null() {
        "no coords".into()
    } else {
        format!("{}, {}", show(&p["lat"]), field(p, &["lon"], "undefined"))
    };
    format!(
        "{} ({}) — {coords}",
        field(p, &["commonName", "id"], "?"),
        field(p, &["placeType"], fallback)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn hub_search_result_labels_the_hub_and_points_to_a_specific_arrivals_stop() {
        let hub = json!({"name": "Waterloo", "id": "HUBWAT", "icsId": "1000254", "modes": ["tube", "bus"]});
        assert_eq!(
            matched_stop(&hub),
            "Waterloo — hub ID: HUBWAT — ICS code: 1000254 — modes: tube, bus — for arrivals, search for a specific station or stop"
        );
    }

    #[test]
    fn station_search_result_keeps_the_stop_id_and_ics_code_distinct() {
        let station = json!({"name": "Waterloo Underground Station", "id": "940GZZLUWLO", "icsId": "1000254", "modes": ["tube"]});
        assert_eq!(
            matched_stop(&station),
            "Waterloo Underground Station — stop ID: 940GZZLUWLO — ICS code: 1000254 — modes: tube"
        );
    }

    #[test]
    fn stop_display_prefers_ics_then_naptan_then_generic_id() {
        assert_eq!(
            stop(&json!({"icsCode": "1000254", "naptanId": "940GZZLUWLO", "id": "HUBWAT"})),
            "?? — ID: 1000254 — ? — modes: ?"
        );
        assert_eq!(
            stop(&json!({"naptanId": "940GZZLUWLO", "id": "HUBWAT"})),
            "?? — ID: 940GZZLUWLO — ? — modes: ?"
        );
        assert_eq!(
            stop(&json!({"id": "HUBWAT"})),
            "?? — ID: HUBWAT — ? — modes: ?"
        );
    }
}
