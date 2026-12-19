const nfMio = new Intl.NumberFormat("de-DE", {
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
});
const nfInt = new Intl.NumberFormat("de-DE", {
  maximumFractionDigits: 0,
});

export const eur = (v: number) =>
  v >= 1e6 ? `${nfMio.format(v / 1e6)} Mio. €` : `${nfInt.format(Math.round(v / 1e3))} Tsd. €`;

