use super::*;

pub(super) fn render(name: &str, a: &Args, data: &Value) -> String {
    let rows = array(data);
    let len = rows.len();
    let id = arg(a, "id");
    let ids = arg(a, "ids");
    let modes = arg(a, "modes");
    let direction = arg(a, "direction");
    match name {
        "line_search" => {
            let query = arg(a, "query");
            let matches = array(&data["searchMatches"]);
            if matches.is_empty() {
                return format!("No lines found matching \"{query}\".");
            }
            let items = joined(matches, "\n", |m| {
                format!(
                    "{} ({}) — ID: {}",
                    field(m, &["lineName", "lineId"], "?"),
                    field(m, &["modeName"], "?"),
                    field(m, &["lineId"], "?")
                )
            });
            format!(
                "Line search results for \"{query}\" ({}):\n\n{items}",
                matches.len()
            )
        }
        "line_lookup" => {
            let items = joined(rows, "\n", line);
            if modes.is_empty() {
                items
            } else {
                format!("Lines for mode(s) \"{modes}\" ({len} total):\n\n{items}")
            }
        }
        "line_status" => {
            let heading = if a.contains_key("severity") {
                let severity = value(a, "severity");
                if rows.is_empty() {
                    return format!("No lines at severity level {severity}.");
                }
                format!("Lines at severity {severity}:")
            } else if dated(a) {
                format!(
                    "Status for {ids} between {} and {}:",
                    iso(arg(a, "startDate")),
                    iso(arg(a, "endDate"))
                )
            } else if !modes.is_empty() {
                format!("Status for {modes} lines:")
            } else {
                "Current line status:".into()
            };
            format!("{heading}\n\n{}", joined(rows, "\n", line))
        }
        "line_disruptions" => {
            let scope = if modes.is_empty() { ids } else { modes };
            if rows.is_empty() {
                return if modes.is_empty() {
                    format!("No active disruptions for lines: {}", value(a, "ids"))
                } else {
                    format!("No active disruptions for mode(s): {modes}")
                };
            }
            let scope = if modes.is_empty() {
                value(a, "ids")
            } else {
                scope.into()
            };
            format!(
                "Disruptions for {scope}:\n\n{}",
                joined(rows, "\n---\n", |d| format!(
                    "Category: {}\nType: {}\nDescription: {}",
                    field(d, &["category"], "Unknown"),
                    field(d, &["type"], "Unknown"),
                    field(d, &["description"], "None")
                ))
            )
        }
        "line_routes" if !modes.is_empty() => {
            if rows.is_empty() {
                return format!("No routes found for mode(s): {modes}");
            }
            let items = joined(rows, "\n", |l| {
                format!(
                    "{} ({}) — ID: {}",
                    field(l, &["name", "id"], "?"),
                    field(l, &["modeName"], "?"),
                    field(l, &["id"], "?")
                )
            });
            format!("Routes for mode(s) \"{modes}\" ({len} lines):\n\n{items}")
        }
        "line_routes" if !ids.is_empty() => {
            if rows.is_empty() {
                return format!("No routes found for lines: {ids}");
            }
            let sections: Vec<_> = rows
                .iter()
                .flat_map(|l| {
                    array(&l["routeSections"]).iter().map(move |r| {
                        format!(
                            "{} ({}) {}: {} → {}",
                            field(l, &["name", "id"], "?"),
                            field(r, &["serviceType"], "Regular"),
                            field(r, &["direction"], "?"),
                            field(r, &["originationName", "originator"], "?"),
                            field(r, &["destinationName", "destination"], "?")
                        )
                    })
                })
                .collect();
            if sections.is_empty() {
                return format!("Lines found but no route sections for: {ids}");
            }
            format!(
                "Routes for {ids} ({} sections):\n\n{}",
                sections.len(),
                sections.join("\n")
            )
        }
        "line_routes" => format!(
            "All TfL routes ({len} lines):\n\n{}",
            joined(rows, "\n", |l| {
                format!(
                    "{} ({})",
                    field(l, &["name", "id"], "??"),
                    field(l, &["modeName"], "?")
                )
            })
        ),
        "line_route_sequence" => {
            let line = field(data, &["lineName"], id);
            let sequences = array(&data["stopPointSequences"]);
            if sequences.is_empty() {
                return format!("No stop sequence found for {line} ({direction}).");
            }
            let branches = sequences
                .iter()
                .enumerate()
                .map(|(i, seq)| {
                    let stops = joined(array(&seq["stopPoint"]), " → ", |s| {
                        field(s, &["name", "id"], "?").into_owned()
                    });
                    format!(
                        "Branch {} ({}): {stops}",
                        field(seq, &["branchId"], &(i + 1).to_string()),
                        field(seq, &["direction"], direction)
                    )
                })
                .collect::<Vec<_>>()
                .join("\n\n");
            format!("Stop sequence for {line} ({direction}):\n\n{branches}")
        }
        "line_stop_points" => format!(
            "Stops on {id} ({len} total):\n\n{}",
            joined(rows, "\n", |s| {
                format!(
                    "{} ({})",
                    field(s, &["commonName"], "??"),
                    field(s, &["id"], "?")
                )
            })
        ),
        "line_arrivals" => {
            let stop = arg(a, "stopPointId");
            if rows.is_empty() {
                return format!("No arrivals found for lines {ids} at stop {stop}.");
            }
            let items = arrivals(rows)
                .into_iter()
                .map(format_arrival)
                .collect::<Vec<_>>()
                .join("\n");
            format!("Arrivals for {ids} at stop {stop}:\n{items}")
        }
        "line_timetable" => {
            let to = arg(a, "toStopPointId");
            let to = if to.is_empty() {
                String::new()
            } else {
                format!(" to {to}")
            };
            format!(
                "Timetable for line {id} from {}{to}:\n\n{}",
                arg(a, "fromStopPointId"),
                serde_json::to_string_pretty(data).expect("serializable JSON")
            )
        }
        "mode_arrivals" => {
            let mode = arg(a, "mode");
            if rows.is_empty() {
                return format!("No arrivals found for mode: {mode}");
            }
            let items = arrivals(rows)
                .into_iter()
                .take(50)
                .map(format_arrival)
                .collect::<Vec<_>>()
                .join("\n");
            format!("Next arrivals for {mode} (showing up to 50):\n\n{items}")
        }
        _ => unreachable!("not a line or mode tool"),
    }
}

fn line(l: &Value) -> String {
    let statuses = if l["lineStatuses"].is_array() {
        joined(array(&l["lineStatuses"]), "; ", |s| {
            let description = field(s, &["statusSeverityDescription"], "?");
            nonempty(&s["reason"]).map_or_else(
                || description.to_string(),
                |reason| format!("{description}: {reason}"),
            )
        })
    } else {
        "No status".into()
    };
    format!(
        "{} ({}) — {statuses}",
        field(l, &["name", "id"], "Unknown"),
        field(l, &["modeName"], "?")
    )
}
