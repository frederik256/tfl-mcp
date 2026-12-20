# tfl-mcp

MCP server for the [Transport for London Unified API](https://api.tfl.gov.uk/) — lines, journeys, stop points, arrivals, bike points, occupancy, road disruptions and more over stdio.

## Installation

```bash
bunx @daanrongen/tfl-mcp
```

To run a checkout instead of the published package, install [Bun](https://bun.sh/), clone this repository, and run `bun install --frozen-lockfile && bun run build`. In the client setup below, use the absolute path to `bun` as the command and the absolute path to the checkout's `dist/main.js` as the sole argument.

## Tools (42 registered)

| Domain            | Tools                                                      | Coverage                                                               |
| ----------------- | ---------------------------------------------------------- | ---------------------------------------------------------------------- |
| **AccidentStats** | `accident_stats`                                           | Road accidents by year                                                 |
| **AirQuality**    | `air_quality`                                              | Live pollution forecasts (NO2, O3, PM10, PM2.5, SO2)                   |
| **BikePoint**     | `bike_point_search`, `bike_point_by_id`                    | Santander Cycles docking stations                                      |
| **Cabwise**       | `cabwise_search`                                           | Licensed taxis & minicabs near a location                              |
| **Journey**       | `journey_plan`                                            | Full journey planner (all modes)                                       |
| **Line**          | 9 tools, including `line_status`                           | Status, routes, disruptions, arrivals, timetables, stop sequences      |
| **Mode**          | `mode_arrivals`                                           | Cross-mode arrival predictions                                         |
| **Occupancy**     | 3 tools                                                    | Car parks, bike docks, EV charge connectors                            |
| **Place**         | 4 tools                                                    | Search, lookup by ID, coordinates, or place type                        |
| **Road**          | `road_lookup`, `road_disruptions`                          | TLRN status, disruptions, closures, roadworks                          |
| **Search**        | `search`                                                  | Full-text TfL site/data search                                         |
| **StopPoint**     | 13 tools, including `stoppoint_search` and `stoppoint_arrivals` | Search, arrivals, disruptions, crowding, routes, taxi ranks, car parks |
| **Vehicle**       | 3 tools                                                    | ULEZ compliance, emissions surcharge, vehicle arrival tracking         |

TfL currently reports that the endpoints for `accident_stats`, `occupancy_charge_connectors`, and `place_search` are retired. The two vehicle compliance endpoints returned 404 and the car park occupancy endpoint returned 500 in live checks. These tools remain registered but cannot return data while their upstream endpoints are unavailable.

## Configuration

### API key (optional but recommended)

Register for a free key at [https://api-portal.tfl.gov.uk/](https://api-portal.tfl.gov.uk/). Without one, requests are rate-limited to ~500/day.

## Setup

### Claude Desktop

Edit `~/Library/Application Support/Claude/claude_desktop_config.json`:

```json
{
  "mcpServers": {
    "tfl": {
      "type": "stdio",
      "command": "bunx",
      "args": ["@daanrongen/tfl-mcp"],
      "env": {
        "TFL_API_KEY": "your-key-here"
      }
    }
  }
}
```

### Claude Code CLI

```bash
claude mcp add --transport stdio --env TFL_API_KEY=your-key-here tfl -- bunx @daanrongen/tfl-mcp
```

## Development

```bash
bun install
bun run dev        # run with --watch
bun test           # run test suite
bun run build      # bundle to dist/main.js
bun run inspect    # open MCP Inspector in browser
```

## Inspecting locally

`bun run inspect` launches the [MCP Inspector](https://github.com/modelcontextprotocol/inspector) against the local build:

```bash
bun run build && bun run inspect
```

This opens the Inspector UI in your browser where you can call any tool interactively and inspect request/response shapes.

## Journey planner — location IDs

The most common failure mode is passing a free-text name to `journey_plan`, which causes TfL to return a 300 disambiguation response. The tool handles this gracefully and returns suggested `parameterValue` IDs to retry with.

Use the `ICS code` from `stoppoint_search` for journey planning and the `stop ID` for `stoppoint_arrivals`. If a search returns an interchange hub, search for the specific station (for example, `Waterloo Underground Station`) to get its arrivals ID.

**Preferred ID formats (most to least reliable):**

| Format      | Example           | Notes                                              |
| ----------- | ----------------- | -------------------------------------------------- |
| ICS code    | `1000129`         | Most reliable — use output from `stoppoint_search` |
| Naptan ID   | `940GZZLUVIC`     | Reliable for tube/rail stations                    |
| Postcode    | `N1C4TB`          | Always resolves unambiguously                      |
| Coordinates | `51.5308,-0.1238` | Always unambiguous                                 |
| Free text   | `King's Cross`    | May trigger disambiguation                         |

**Common station ICS codes:**

| Station                  | ICS code  |
| ------------------------ | --------- |
| King's Cross St. Pancras | `1000129` |
| Victoria                 | `1000248` |
| Waterloo                 | `1000254` |
| London Bridge            | `1000135` |
| Paddington               | `1000184` |
| Liverpool Street         | `1000134` |
| Euston                   | `1000078` |
| Canary Wharf             | `1001006` |
| Brixton                  | `1000023` |
| Stratford                | `1000222` |

## Architecture

```
src/
├── config.ts           # Effect Config — TFL_API_KEY
├── main.ts             # Entry point — ManagedRuntime + StdioServerTransport
├── domain/
│   ├── TflClient.ts    # Context.Tag service interface
│   └── errors.ts       # TflError, TflDisambiguationError
├── infra/
│   ├── TflClientLive.ts  # Layer.effect — HTTP client with disambiguation handling
│   └── TflClientTest.ts  # In-memory test adapter
└── mcp/
    ├── server.ts       # McpServer wired to ManagedRuntime
    ├── utils.ts        # formatSuccess, formatError, formatDisambiguation
    └── tools/          # One module per TfL domain (13 files)
```

## License

MIT
