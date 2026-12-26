import { describe, expect, it } from 'vitest';
import vectors from '../../../../shared/contracts/gst-vectors.json';
import { priceLine, toPaise } from './money';

describe('GST-inclusive pricing', () => {
  it.each(vectors)('matches the server and the desktop counter: $name', (v) => {
    const line = priceLine(v.quantity, v.unit_price, toPaise(v.discount), v.gst_rate);
    expect([line.net, line.taxable, line.cgst, line.sgst]).toEqual([v.net, v.taxable, v.cgst, v.sgst].map(toPaise));
  });

  it('always adds back up to the price on the shelf', () => {
    for (let price = 0.01; price < 50; price += 0.01) {
      const line = priceLine(1, price, 0, 18);
      expect(line.taxable + line.cgst + line.sgst).toBe(line.net);
    }
  });

  it('never discounts a line below zero', () => {
    expect(priceLine(1, 10, 99_999, 5).net).toBe(0);
  });
});
