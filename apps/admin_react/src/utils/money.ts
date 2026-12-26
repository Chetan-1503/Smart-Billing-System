/**
 * GST-inclusive bill arithmetic in whole paise. Same rules as the server
 * (`money.rs`) and the desktop counter (`Money.cs`); all three are tested
 * against `shared/contracts/gst-vectors.json`.
 */
export const toPaise = (rupees: number): number => {
  const scaled = rupees * 100;
  return Math.round(scaled + Math.sign(scaled) * 1e-6);
};

export const toRupees = (paise: number): number => paise / 100;

export interface LineAmounts {
  gross: number;
  discount: number;
  net: number;
  taxable: number;
  cgst: number;
  sgst: number;
}

/** Shelf prices already include GST, so the tax is taken out of the price, never added. */
export const priceLine = (quantity: number, unitPrice: number, discount: number, gstRate: number): LineAmounts => {
  const gross = toPaise(quantity * unitPrice);
  const allowed = Math.min(Math.max(discount, 0), gross);
  const net = gross - allowed;
  const taxable = Math.round(net / (1 + gstRate / 100));
  const tax = net - taxable;
  const sgst = Math.floor(tax / 2);
  return { gross, discount: allowed, net, taxable, cgst: tax - sgst, sgst };
};
