function luminance(hex: string) {
  const value = /^#([0-9a-f]{6})$/i.exec(hex)?.[1];
  if (!value) return 0;
  const [r, g, b] = [0, 2, 4].map((i) => {
    const c = parseInt(value.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
}

/** Text on a solid chip: white when it reads at 4.5:1, else near-black. */
export const inkOn = (color: string) =>
  1.05 / (luminance(color) + 0.05) >= 4.5 ? '#ffffff' : '#16181a';
