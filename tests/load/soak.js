// Soak test for Dividex billing API
// Long-running stability test
// Run with: k6 run tests/load/soak.js -e BASE_URL=http://localhost:3000

import http from 'k6/http';
import { check, sleep } from 'k6';
import { Rate, Trend, Counter } from 'k6/metrics';

export const options = {
  stages: [
    { duration: '5m', target: 50 },   // Ramp up
    { duration: '30m', target: 50 },  // Sustained load for 30 minutes
    { duration: '5m', target: 0 },    // Ramp down
  ],
  thresholds: {
    http_req_duration: ['p(95)<1000', 'p(99)<2000'],
    http_req_failed: ['rate<0.01'],
    checks: ['rate>0.99'],
  },
};

const BASE_URL = __ENV.BASE_URL || 'http://localhost:3000';
const BILLING_BASE = `${BASE_URL}/api/v1`;

const errorRate = new Rate('errors');
const billCreateDuration = new Trend('bill_create_duration');
const billListDuration = new Trend('bill_list_duration');
const billsCreated = new Counter('bills_created');

export default function () {
  const headers = {
    'Content-Type': 'application/json',
    'Authorization': `Bearer ${__ENV.ACCESS_TOKEN || 'test-token'}`,
  };

  // Alternate between list and create
  if (__ITER % 2 === 0) {
    // List bills
    const listStart = new Date();
    const listRes = http.get(`${BILLING_BASE}/bills`, { headers });
    billListDuration.add(new Date() - listStart);
    check(listRes, { 'list bills status 200': (r) => r.status === 200 });
    errorRate.add(listRes.status !== 200);
  } else {
    // Create bill
    const billPayload = JSON.stringify({
      household_id: __ENV.HOUSEHOLD_ID || '00000000-0000-0000-0000-000000000001',
      name: `Soak Test Bill ${__VU}-${__ITER}`,
      category: 'Market',
      period_start: '2025-01-01',
      period_end: '2025-01-31',
      total_amount: { cents: 10000 },
      notes: 'Soak test bill',
      items: [
        { description: 'Item 1', quantity: 1, unit_price: { cents: 5000 }, category: 'Food', split_method: 'PerItem' },
      ],
    });

    const createStart = new Date();
    const createRes = http.post(`${BILLING_BASE}/bills`, billPayload, { headers });
    billCreateDuration.add(new Date() - createStart);
    check(createRes, { 'create bill status 201': (r) => r.status === 201 });
    errorRate.add(createRes.status !== 201);
    if (createRes.status === 201) {
      billsCreated.add(1);
    }
  }

  sleep(2);
}

export function handleSummary(data) {
  return {
    'stdout': textSummary(data, { indent: ' ', enableColors: true }),
    'summary.json': JSON.stringify(data),
  };
}

function textSummary(data) {
  let out = '\n=== Soak Test Summary ===\n';
  for (const [metric, values] of Object.entries(data.metrics)) {
    out += `${metric}: ${JSON.stringify(values.values, null, 2)}\n`;
  }
  return out;
}