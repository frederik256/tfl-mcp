use super::*;

pub(super) fn render(name: &str, a: &Args, data: &Value) -> String {
    let rows = array(data);
    let len = rows.len();
    let id = arg(a, "id");
    let ids = arg(a, "ids");
    let lat = value(a, "lat");
    let lon = value(a, "lon");
    let query = arg(a, "query");
    match name {
        "accident_stats" => accidents(&value(a, "year"), rows),
        "air_quality" => air(data),
        "bike_point_search" => {
            let filter = if query.is_empty() {
                String::new()
            } else {
                format!(" matching \"{query}\"")
            };
            if rows.is_empty() {
                return format!("No bike points found{filter}.");
            }
            format!(
                "Found {len} bike points{filter}:\n\n{}",
                joined(rows, "\n", bike)
            )
        }
        "bike_point_by_id" => bike(data),
        "cabwise_search" => {
            let operators = array(&data["Operators"]["OperatorList"]);
            if operators.is_empty() {
                return format!("No licensed taxi/minicab operators found near ({lat}, {lon}).");
            }
            format!(
                "Taxi/minicab operators near ({lat}, {lon}) ({}):\n\n{}",
                operators.len(),
                joined(operators, "\n", operator)
            )
        }
        "occupancy_car_parks" if !id.is_empty() => car_park(data),
        "occupancy_car_parks" => {
            if rows.is_empty() {
                return "No car park occupancy data available.".into();
            }
            format!(
                "Car park occupancy ({len} parks):\n\n{}",
                joined(rows, "\n\n", car_park)
            )
        }
        "occupancy_bike_points" => format!(
            "Bike point occupancy:\n\n{}",
            joined(rows, "\n", |bp| {
                format!(
                    "{}: {} bikes, {} empty docks, {} total",
                    field(bp, &["name", "id"], "?"),
                    field(bp, &["bikesCount"], "?"),
                    field(bp, &["emptyDocks"], "?"),
                    field(bp, &["totalDocks"], "?")
                )
            })
        ),
        "occupancy_charge_connectors" => {
            let heading = if !ids.is_empty() {
                "Charge connector statuses:".into()
            } else if rows.is_empty() {
                return "No charge connector data available.".into();
            } else {
                format!("Charge connector statuses ({len} connectors):")
            };
            format!(
                "{heading}\n\n{}",
                joined(rows, "\n", |c| format!(
                    "{}: {}",
                    field(c, &["sourceSystemPlaceId", "id"], "?"),
                    field(c, &["status"], "?")
                ))
            )
        }
        "place_search" => {
            let name = arg(a, "name");
            if rows.is_empty() {
                return format!("No places found matching \"{name}\".");
            }
            format!(
                "Places matching \"{name}\" ({len} results):\n\n{}",
                joined(rows, "\n", place)
            )
        }
        "place_by_id" => place(data),
        "place_by_geo" => {
            if rows.is_empty() {
                return format!("No places found near ({lat}, {lon}).");
            }
            format!(
                "Places near ({lat}, {lon}) ({len}):\n\n{}",
                joined(rows, "\n", place)
            )
        }
        "place_by_type" => format!(
            "Places of type \"{}\" ({len}):\n\n{}",
            arg(a, "types"),
            joined(rows, "\n", place)
        ),
        "road_lookup" => {
            let heading = if ids.is_empty() {
                format!("Road network status ({len} roads):")
            } else {
                "Road status:".into()
            };
            format!(
                "{heading}\n\n{}",
                joined(rows, "\n\n", |r| format!(
                    "Road: {}\nStatus: {}",
                    field(r, &["displayName", "id"], "Unknown"),
                    field(
                        r,
                        &["statusSeverityDescription", "statusSeverity"],
                        "Unknown"
                    )
                ))
            )
        }
        "road_disruptions" => {
            if rows.is_empty() {
                return if ids.is_empty() {
                    "No active road disruptions on the TLRN.".into()
                } else {
                    format!("No active disruptions for roads: {ids}")
                };
            }
            let heading = if ids.is_empty() {
                format!("All TLRN disruptions ({len}):")
            } else {
                format!("Disruptions on {ids}:")
            };
            format!("{heading}\n\n{}", joined(rows, "\n---\n", road_disruption))
        }
        "search" => {
            let matches = array(&data["matches"]);
            let is_bus = arg(a, "scope") == "bus_schedules";
            if matches.is_empty() {
                let label = if is_bus {
                    "bus schedule documents"
                } else {
                    "results"
                };
                return format!("No {label} found for \"{query}\".");
            }
            let label = if is_bus {
                "Bus schedule results"
            } else {
                "Search results"
            };
            format!(
                "{label} for \"{query}\" ({} of {}):\n\n{}",
                matches.len(),
                field(data, &["total"], "?"),
                joined(matches, "\n", search_match)
            )
        }
        "vehicle_emission_surcharge" | "vehicle_ulez_compliance" => {
            let ulez = name == "vehicle_ulez_compliance";
            if rows.is_empty() {
                let label = if ulez {
                    "ULEZ compliance"
                } else {
                    "emission surcharge"
                };
                return format!("No {label} data found for VRM: {}", arg(a, "vrm"));
            }
            joined(rows, "\n\n", |v| compliance(v, ulez))
        }
        "vehicle_arrivals" => {
            let vehicle_ids = arg(a, "vehicleIds");
            if rows.is_empty() {
                return format!("No arrival predictions for vehicle(s): {vehicle_ids}");
            }
            let formatted = arrivals(rows)
                .into_iter()
                .map(|a| {
                    format!(
                        "{} — {} → {} via {} ({})",
                        field(a, &["stationName"], "?"),
                        field(a, &["lineName"], "?"),
                        field(a, &["destinationName"], "?"),
                        field(a, &["platformName"], "?"),
                        arrival_time(a)
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            format!("Arrivals for vehicle(s) {vehicle_ids}:\n\n{formatted}")
        }
        _ => unreachable!("tool must be in catalog"),
    }
}

fn accidents(year: &str, rows: &[Value]) -> String {
    if rows.is_empty() {
        return format!("No accident records found for {year}.");
    }
    let mut counts = Vec::<(Cow<'_, str>, usize)>::new();
    for a in rows {
        let severity = field(a, &["severity"], "Unknown");
        if let Some((_, count)) = counts.iter_mut().find(|(k, _)| *k == severity) {
            *count += 1;
        } else {
            counts.push((severity, 1));
        }
    }
    let summary = counts
        .into_iter()
        .map(|(sev, n)| format!("{sev}: {n}"))
        .collect::<Vec<_>>()
        .join(", ");
    let incidents = joined(&rows[..rows.len().min(10)], "\n", |a| {
        let coords = if a["lat"].is_null() {
            "unknown location".into()
        } else {
            format!("{}, {}", show(&a["lat"]), field(a, &["lon"], "undefined"))
        };
        let location = field(a, &["location"], &coords);
        let date = nonempty(&a["date"])
            .map_or_else(|| "?".into(), |s| s.chars().take(10).collect::<String>());
        let borough = nonempty(&a["borough"]).map_or_else(String::new, |b| format!(" ({b})"));
        format!(
            "{date} — {} — {location}{borough} — {} casualty(ies)",
            field(a, &["severity"], "?"),
            array(&a["casualties"]).len()
        )
    });
    format!(
        "Accident statistics for {year} ({} total — {summary}):\n\nFirst 10 incidents:\n{incidents}",
        rows.len()
    )
}

fn air(data: &Value) -> String {
    let mut lines = Vec::new();
    for (key, label) in [
        ("updatePeriod", "Update Period"),
        ("updateFrequency", "Update Frequency"),
        ("disclaimerText", "\nDisclaimer"),
    ] {
        if let Some(v) = nonempty(&data[key]) {
            lines.push(format!("{label}: {v}"));
        }
    }
    let forecasts = array(&data["currentForecast"]);
    if !forecasts.is_empty() {
        lines.push("\n--- Current Air Quality Forecasts ---".into());
        for f in forecasts {
            lines.push(format!(
                "\nForecast Type: {}",
                field(f, &["forecastType"], "Unknown")
            ));
            lines.push(format!("Band: {}", field(f, &["forecastBand"], "Unknown")));
            for (key, label) in [
                ("forecastSummary", "Summary"),
                ("nO2Band", "NO2"),
                ("o3Band", "O3"),
                ("pM10Band", "PM10"),
                ("pM25Band", "PM2.5"),
                ("sO2Band", "SO2"),
            ] {
                if let Some(v) = nonempty(&f[key]) {
                    lines.push(format!("{label}: {v}"));
                }
            }
            if let Some(details) = nonempty(&f["forecastText"]) {
                let mut stripped = String::new();
                let mut rest = details;
                while let Some((before, from_tag)) = rest.split_once('<') {
                    stripped.push_str(before);
                    let Some((_, after)) = from_tag.split_once('>') else {
                        stripped.push('<');
                        rest = from_tag;
                        break;
                    };
                    rest = after;
                }
                stripped.push_str(rest);
                lines.push(format!("Details: {stripped}"));
            }
            lines.push("---".into());
        }
    }
    lines.join("\n")
}

fn coordinate(v: &Value) -> String {
    v.as_f64().map_or_else(|| "?".into(), |n| format!("{n:.5}"))
}

fn bike(bp: &Value) -> String {
    let mut lines = vec![
        format!("ID: {}", field(bp, &["id"], "Unknown")),
        format!("Name: {}", field(bp, &["commonName"], "Unknown")),
        format!(
            "Location: {}, {}",
            coordinate(&bp["lat"]),
            coordinate(&bp["lon"])
        ),
    ];
    for (key, label) in [
        ("NbBikes", "Bikes Available"),
        ("NbEmptyDocks", "Empty Docks"),
        ("NbDocks", "Total Docks"),
        ("Installed", "Installed"),
        ("Locked", "Locked"),
    ] {
        let prop = array(&bp["additionalProperties"])
            .iter()
            .find(|p| p["key"] == key)
            .map_or(Cow::Borrowed("N/A"), |p| field(p, &["value"], "N/A"));
        lines.push(format!("{label}: {prop}"));
    }
    lines.push("---".into());
    lines.join("\n")
}

fn operator(op: &Value) -> String {
    let contact = [("BookingsPhoneNumber", "Tel"), ("BookingsEmail", "Email")]
        .into_iter()
        .filter_map(|(k, label)| nonempty(&op[k]).map(|v| format!("{label}: {v}")))
        .collect::<Vec<_>>()
        .join(", ");
    let contact = if contact.is_empty() {
        "no contact details"
    } else {
        &contact
    };
    let wheelchair = if op["WheelchairAccessible"] == "Yes" {
        " [wheelchair accessible]"
    } else {
        ""
    };
    format!(
        "{} ({}){wheelchair} — {contact}",
        field(op, &["TradingName", "OrganisationName"], "Unknown"),
        field(op, &["OperatorType"], "?")
    )
}

fn car_park(cp: &Value) -> String {
    let mut lines = vec![format!("Car Park: {}", field(cp, &["name", "id"], "?"))];
    if cp["bays"].is_array() {
        let bays = joined(array(&cp["bays"]), "\n", |b| {
            format!(
                "  {}: {} free / {} total",
                field(b, &["bayType"], "?"),
                field(b, &["free"], "?"),
                field(b, &["bayCount"], "?")
            )
        });
        if !bays.is_empty() {
            lines.push(bays);
        }
    } else {
        lines.push("  No bay data".into());
    }
    if let Some(note) = nonempty(&cp["message"]) {
        lines.push(format!("  Note: {note}"));
    }
    lines.join("\n")
}

fn place(p: &Value) -> String {
    format!(
        "{} ({}) — ID: {} — {}, {}",
        field(p, &["commonName"], "??"),
        field(p, &["placeType"], "?"),
        field(p, &["id"], "?"),
        coordinate(&p["lat"]),
        coordinate(&p["lon"])
    )
}

fn road_disruption(d: &Value) -> String {
    let subcategory = nonempty(&d["subCategory"]).map_or_else(String::new, |c| format!(" / {c}"));
    let mut lines = vec![
        format!("ID: {}", field(d, &["id"], "?")),
        format!("Category: {}{subcategory}", field(d, &["category"], "?")),
        format!(
            "Severity: {} ({})",
            field(d, &["severity"], "?"),
            field(d, &["level"], "?")
        ),
    ];
    for (key, label) in [
        ("comments", "Comments"),
        ("currentUpdate", "Update"),
        ("startDateTime", "Start"),
        ("endDateTime", "End"),
    ] {
        if let Some(v) = nonempty(&d[key]) {
            lines.push(format!("{label}: {v}"));
        }
    }
    let streets = array(&d["streets"]);
    if !streets.is_empty() {
        lines.push(format!(
            "Streets: {}",
            joined(streets, ", ", |s| {
                let closure =
                    nonempty(&s["closure"]).map_or_else(String::new, |c| format!(" ({c})"));
                format!("{}{closure}", field(s, &["name"], "?"))
            })
        ));
    }
    lines.join("\n")
}

fn search_match(m: &Value) -> String {
    let mut parts = vec![field(m, &["name", "id"], "?").into_owned()];
    let modes = array(&m["modes"]);
    if !modes.is_empty() {
        parts.push(format!(
            "modes: {}",
            joined(modes, ", ", |m| show(m).into_owned())
        ));
    }
    if let Some(zone) = nonempty(&m["zone"]) {
        parts.push(format!("zone: {zone}"));
    }
    if let Some(url) = nonempty(&m["url"]) {
        parts.push(url.into());
    }
    parts.join(" — ")
}

fn compliance(v: &Value, ulez: bool) -> String {
    let make_model = format!(
        "Make/Model: {} {}",
        field(v, &["make"], "?"),
        field(v, &["model"], "")
    );
    let mut lines = vec![
        format!("VRM: {}", field(v, &["vrm"], "?")),
        make_model.trim().into(),
        format!("Type: {}", field(v, &["type"], "?")),
        format!("Colour: {}", field(v, &["colour"], "?")),
    ];
    if ulez {
        lines.push(format!(
            "ULEZ Compliance: {}",
            field(v, &["compliance"], "?")
        ));
        return lines.join("\n");
    }
    let flag = |key| v.get(key).map_or(Cow::Borrowed("undefined"), show);
    lines.push(format!("ULEZ Compliant: {}", flag("isUlezCompliant")));
    lines.push(format!("CAZ Compliant: {}", flag("isCazCompliant")));
    if let Some(status) = nonempty(&v["compliant"]) {
        lines.push(format!("Status: {status}"));
    }
    let charges = array(&v["charges"]);
    if !charges.is_empty() {
        lines.push("Charges:".into());
        for c in charges {
            lines.push(format!(
                "  {}: {}{} ({} – {})",
                field(c, &["chargeIdentifier"], "?"),
                field(c, &["chargeCurrency"], "£"),
                field(c, &["chargeValue"], "?"),
                field(c, &["chargeStartDate"], "?"),
                field(c, &["chargeEndDate"], "?")
            ));
        }
    }
    if let Some(note) = nonempty(&v["message"]) {
        lines.push(format!("Note: {note}"));
    }
    lines.join("\n")
}
