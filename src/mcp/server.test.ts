import { expect, it } from "bun:test";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";

it("keeps stdio protocol output clean and handles TfL's live stop response shapes", async () => {
  const client = new Client({ name: "tfl-mcp-test", version: "1.0.0" });
  const protocolErrors: Error[] = [];
  client.onerror = (error) => protocolErrors.push(error);
  const transport = new StdioClientTransport({
    command: process.execPath,
    cwd: new URL("../..", import.meta.url).pathname,
    args: [
      "-e",
      `
        globalThis.fetch = async (input) => {
          const { pathname, searchParams } = new URL(input);
          if (pathname === "/StopPoint/Search" && searchParams.get("query") === "Waterloo") {
            return Response.json({
              matches: [{ id: "HUBWAT", icsId: "1000254", name: "Waterloo", modes: ["tube"] }],
              total: 1,
            });
          }
          if (pathname === "/StopPoint/Search" &&
              searchParams.get("query") === "Waterloo Underground Station") {
            return Response.json({
              matches: [{
                id: "940GZZLUWLO", icsId: "1000254", name: "Waterloo Underground Station",
                modes: ["tube"],
              }],
              total: 1,
            });
          }
          if (pathname === "/StopPoint/Mode/tube" && searchParams.get("page") === "1") {
            return Response.json({
              stopPoints: [{ commonName: "Acton Town Underground Station" }],
              page: 1,
            });
          }
          if (pathname === "/StopPoint/Mode/tube" && searchParams.get("page") === "2") {
            return Response.json({
              stopPoints: [{ commonName: "Waterloo Underground Station" }],
              page: 2,
            });
          }
          if (pathname === "/StopPoint" && searchParams.get("lat") === "51.5" &&
              searchParams.get("lon") === "-0.1" &&
              searchParams.get("stopTypes") === "NaptanMetroStation") {
            return Response.json({ stopPoints: [{ commonName: "Waterloo Underground Station" }] });
          }
          return Response.json({ message: "Unexpected TfL request" }, { status: 404 });
        };
        await import("./src/main.ts");
      `,
    ],
    env: { TFL_API_KEY: "" },
    stderr: "ignore",
  });

  try {
    await client.connect(transport);
    const search = await client.callTool({
      name: "stoppoint_search",
      arguments: { query: "Waterloo Underground Station" },
    });
    expect(search.isError).not.toBe(true);
    expect(search.content).toEqual([
      {
        type: "text",
        text: expect.stringContaining(
          "Waterloo Underground Station — stop ID: 940GZZLUWLO — ICS code: 1000254",
        ),
      },
    ]);

    const hub = await client.callTool({
      name: "stoppoint_search",
      arguments: { query: "Waterloo" },
    });
    expect(hub.isError).not.toBe(true);
    expect(hub.content).toEqual([
      {
        type: "text",
        text: expect.stringContaining(
          "Waterloo — hub ID: HUBWAT — ICS code: 1000254 — modes: tube — for arrivals, search for a specific station or stop",
        ),
      },
    ]);

    const firstPage = await client.callTool({
      name: "stoppoint_lookup",
      arguments: { modes: "tube" },
    });
    expect(firstPage.isError).not.toBe(true);
    expect(firstPage.content).toEqual([
      {
        type: "text",
        text: expect.stringContaining(
          'Stop points for mode(s) "tube" (page 1, 1 results):\n\nActon Town Underground Station',
        ),
      },
    ]);

    const lookup = await client.callTool({
      name: "stoppoint_lookup",
      arguments: { modes: "tube", page: 2 },
    });
    expect(lookup.isError).not.toBe(true);
    expect(lookup.content).toEqual([
      { type: "text", text: expect.stringContaining("Waterloo Underground Station") },
    ]);

    const nearby = await client.callTool({
      name: "stoppoint_by_geo",
      arguments: { lat: 51.5, lon: -0.1, stopTypes: "NaptanMetroStation" },
    });
    expect(nearby.isError).not.toBe(true);
    expect(nearby.content).toEqual([
      { type: "text", text: expect.stringContaining("Waterloo Underground Station") },
    ]);
    expect(protocolErrors).toEqual([]);
  } finally {
    await client.close();
  }
});
