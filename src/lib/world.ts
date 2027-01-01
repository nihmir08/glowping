/** The outlines of all countries and the way from degrees to the map: everything lies between 0 and 1. */
export interface World {
  land: Path2D;
  borders: Path2D;
  /** Where the name of a country fits best, and how much room is there. */
  names: { code: string; x: number; y: number; width: number }[];
}

const radians = Math.PI / 180;
/** Mercator, as in all online maps: directions are right, areas far north are too large. */
export const project = (longitude: number, latitude: number): [number, number] => {
  const flat = Math.max(-84, Math.min(84, latitude)) * radians;
  return [(longitude + 180) / 360, 0.5 - Math.log(Math.tan(Math.PI / 4 + flat / 2)) / (2 * Math.PI)];
};

let loading: Promise<World> | undefined;

/** Only loaded when the map is opened. Explained in scripts/world.mjs. */
export const world = () =>
  (loading ??= import('../assets/world.json').then(({ default: data }) => {
    const [[sx, sy], [tx, ty]] = [data.scale, data.translate];
    const lines = (data.lines as number[][]).map((steps) => {
      const points: [number, number][] = [];
      for (let i = 0, x = 0, y = 0; i < steps.length; i += 2) points.push(project((x += steps[i]) * sx + tx, (y += steps[i + 1]) * sy + ty));
      return points;
    });
    const land = new Path2D();
    const borders = new Path2D();
    // Russia and a few islands continue beyond the edge of the map instead of jumping to the other side.
    let last = 0;
    const draw = (path: Path2D, points: [number, number][], begin: boolean) =>
      points.forEach(([x, y], i) => {
        const first = begin && !i;
        const near = first ? x : x + Math.round(last - x);
        if (first) path.moveTo(near, y);
        else path.lineTo(near, y);
        last = near;
      });
    for (const area of data.countries as number[][][]) {
      for (const ring of area) {
        ring.forEach((line, i) => draw(land, line < 0 ? lines[~line].toReversed() : lines[line], !i));
        land.closePath();
      }
    }
    for (const line of lines) draw(borders, line, true);
    const names = (data.names as [string, number, number, number][]).map(([code, longitude, latitude, width]) => {
      const [x, y] = project(longitude, latitude);
      return { code, x, y, width: width / 360 };
    });
    return { land, borders, names };
  }));

interface Point {
  latitude: number;
  longitude: number;
}

/** On the surface of the earth. */
export function kilometersBetween(a: Point, b: Point) {
  const [lat1, lat2] = [a.latitude * radians, b.latitude * radians];
  const h = Math.sin((lat2 - lat1) / 2) ** 2 + Math.cos(lat1) * Math.cos(lat2) * Math.sin(((b.longitude - a.longitude) * radians) / 2) ** 2;
  return 2 * 6371 * Math.asin(Math.min(1, Math.sqrt(h)));
}
