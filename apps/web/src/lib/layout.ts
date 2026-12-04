export interface Slot {
  start: number;
  end: number;
}
export interface Placed<T> {
  item: T;
  column: number;
  columns: number;
}

/** Side-by-side columns for overlapping intervals; touching ones stack. */
export function layoutColumns<T extends Slot>(items: T[]): Placed<T>[] {
  const sorted = [...items].sort((a, b) => a.start - b.start || b.end - a.end);
  const result: Placed<T>[] = [];
  let cluster: Placed<T>[] = [];
  let ends: number[] = [];
  let clusterEnd = -1;
  const flush = () => {
    for (const placed of cluster) placed.columns = ends.length;
    result.push(...cluster);
    cluster = [];
    ends = [];
  };
  for (const item of sorted) {
    if (item.start >= clusterEnd) flush();
    let column = ends.findIndex((end) => end <= item.start);
    if (column < 0) column = ends.length;
    ends[column] = Math.max(item.end, item.start + 20);
    clusterEnd = Math.max(clusterEnd, ends[column]!);
    cluster.push({ item, column, columns: 1 });
  }
  flush();
  return result;
}
