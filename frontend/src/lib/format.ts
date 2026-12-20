const nfMio = new Intl.NumberFormat("de-DE", {
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
});
const nfInt = new Intl.NumberFormat("de-DE", {
  maximumFractionDigits: 0,
});

export const eur = (v: number) => {
  const abs = Math.abs(v);
  const sign = v < 0 ? "−" : "";
  return abs >= 1e6
    ? `${sign}${nfMio.format(abs / 1e6)} Mio. €`
    : `${sign}${nfInt.format(Math.round(abs / 1e3))} Tsd. €`;
};

export const eurSigned = (v: number) => {
  if (v === 0) return "±0,0 Mio. €";
  const abs = Math.abs(v);
  const sign = v > 0 ? "+" : "−";
  return abs >= 1e6
    ? `${sign}${nfMio.format(abs / 1e6)} Mio. €`
    : `${sign}${nfInt.format(Math.round(abs / 1e3))} Tsd. €`;
};

