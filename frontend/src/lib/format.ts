export const eur = (v: number) =>
  v >= 1e6 ? `${(v / 1e6).toFixed(v >= 1e8 ? 0 : 1)} Mio. €` : `${Math.round(v / 1e3)} Tsd. €`;
