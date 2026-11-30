const UNIDADES = ["B", "KB", "MB", "GB", "TB"];

/** 1536 → "1,5 KB" (base 1024, vírgula decimal). */
export function bytes(n: number): string {
  let v = n;
  let u = 0;
  while (v >= 1024 && u < UNIDADES.length - 1) {
    v /= 1024;
    u++;
  }
  if (u === 0) return `${n} B`;
  return `${v.toLocaleString("pt-BR", { maximumFractionDigits: v < 10 ? 2 : 1 })} ${UNIDADES[u]}`;
}

export function numero(n: number): string {
  return n.toLocaleString("pt-BR");
}

export function data(ms: number): string {
  if (!ms) return "—";
  return new Date(ms).toLocaleString("pt-BR", { dateStyle: "short", timeStyle: "short" });
}

export function percentual(parte: number, total: number): number {
  return total > 0 ? (parte / total) * 100 : 0;
}
