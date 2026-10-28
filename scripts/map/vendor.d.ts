// Minimal types for map tooling that ships without TypeScript declarations.

declare module "mapshaper" {
  /** Runs mapshaper CLI commands in memory. Inputs not in `input` are read from disk; outputs are returned, not written. */
  export function applyCommands(
    commands: string,
    input?: Record<string, string | Uint8Array | object>,
  ): Promise<Record<string, string | Uint8Array>>;
  const mapshaper: { applyCommands: typeof applyCommands };
  export default mapshaper;
}

declare module "polylabel" {
  /** Pole of inaccessibility: the interior point farthest from the polygon's edges. */
  export default function polylabel(polygon: number[][][], precision?: number): [number, number] & { distance: number };
}
