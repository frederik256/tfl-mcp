# TfL MCP server

An MCP stdio server for the [Transport for London Unified API](https://api.tfl.gov.uk/). It exposes live arrivals and line status, journey planning, stop lookup and search, and other TfL data.

## Install

With [Rust and Cargo](https://rustup.rs/) (Rust 1.88 or later):

```sh
cargo install --locked --git https://github.com/frederik256/tfl-mcp
```

Or build a checkout:

```sh
git clone https://github.com/frederik256/tfl-mcp
cd tfl-mcp
cargo build --release --locked
```

Use the executable in `target/release/` for a source build or in your Cargo bin directory for `cargo install`. On Windows, the filename is `tfl-mcp.exe`. The process waits for MCP messages on stdin; diagnostic output goes to stderr.

## Connect a client

An API key is optional. Set `TFL_APP_KEY` to a key from the [TfL API portal](https://api-portal.tfl.gov.uk/) for higher rate limits. The previous `TFL_API_KEY` variable is still supported and takes precedence if both are set. Omit `env` when running anonymously.

**Claude Desktop:** In Settings → Developer → Edit Config, add this entry to `claude_desktop_config.json`. Restart Claude Desktop after saving.

```json
{
  "mcpServers": {
    "tfl": {
      "command": "/absolute/path/to/tfl-mcp",
      "args": [],
      "env": { "TFL_APP_KEY": "your-key-here" }
    }
  }
}
```

**VS Code:** Add this entry to the workspace or user `mcp.json`. Replace the example command with the full executable path in each config.

```json
{
  "servers": {
    "tfl": {
      "type": "stdio",
      "command": "/absolute/path/to/tfl-mcp",
      "args": [],
      "env": { "TFL_APP_KEY": "${input:tfl-app-key}" }
    }
  },
  "inputs": [
    {
      "type": "promptString",
      "id": "tfl-app-key",
      "description": "TfL API key",
      "password": true
    }
  ]
}
```

## Tools (42)

| Domain | Tools |
| --- | --- |
| AccidentStats | `accident_stats` |
| AirQuality | `air_quality` |
| BikePoint | `bike_point_search`, `bike_point_by_id` |
| Cabwise | `cabwise_search` |
| Journey | `journey_plan` |
| Line | `line_search`, `line_lookup`, `line_status`, `line_disruptions`, `line_routes`, `line_route_sequence`, `line_stop_points`, `line_arrivals`, `line_timetable` |
| Mode | `mode_arrivals` |
| Occupancy | `occupancy_car_parks`, `occupancy_bike_points`, `occupancy_charge_connectors` |
| Place | `place_search`, `place_by_id`, `place_by_geo`, `place_by_type` |
| Road | `road_lookup`, `road_disruptions` |
| Search | `search` |
| StopPoint | `stoppoint_search`, `stoppoint_by_ids`, `stoppoint_lookup`, `stoppoint_by_sms`, `stoppoint_by_geo`, `stoppoint_service_types`, `stoppoint_arrivals`, `stoppoint_disruptions`, `stoppoint_reachable_from`, `stoppoint_direction`, `stoppoint_route`, `stoppoint_crowding`, `stoppoint_places` |
| Vehicle | `vehicle_emission_surcharge`, `vehicle_ulez_compliance`, `vehicle_arrivals` |

Try `line_status` with `{"ids":"victoria"}`, or search for `Waterloo Underground Station` with `stoppoint_search`. Pass its **stop ID** (`940GZZLUWLO`) to `stoppoint_arrivals` and its **ICS code** (`1000254`) to `journey_plan`. A hub ID such as `HUBWAT` is not an arrivals ID; refine the search to the specific station or stop. For free-text journeys, if TfL asks you to disambiguate a location, retry with one of the returned `parameterValue` identifiers.

### Upstream limitations

Six tools remain registered for compatibility but could not return data in live checks:

- `accident_stats`, `occupancy_charge_connectors`, and `place_search`: TfL reports these APIs are retired (HTTP 403).
- `vehicle_emission_surcharge` and `vehicle_ulez_compliance`: TfL returned HTTP 404.
- `occupancy_car_parks`: TfL returned HTTP 500.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The tests run offline against a mocked TfL API and also start the executable as an MCP stdio subprocess. To call every tool against live TfL and print the full MCP outputs:

```sh
cargo build --locked
cargo run --locked --example live_smoke -- ./target/debug/tfl-mcp
```

Expected upstream errors are printed as tool errors, separately from MCP call failures. Tag-triggered releases attach binaries to GitHub Releases; the Rust server is not published to npm.

## License

MIT
